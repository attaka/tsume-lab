//! Verify only supplied edges of a YaneuraOu certificate. No solver or TT.
use rust_tsume::{
    board::{Board, DefenderHandMode, Move},
    movegen::{checking_moves, in_check, legal_moves},
    proof::{ProofDag, ProofDagNode, ProofId},
    proof_history::{check_proof_dag_history_for, HistoryContract, HistoryVerdict},
};
use serde::Deserialize;
use serde_json::json;
use std::{env, io};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Node {
    #[serde(rename = "move")]
    token: String,
    children: Vec<usize>,
}

struct Tree(Vec<(Move, Tree)>);

impl Tree {
    // Bound recursion before accepting arbitrary child indices. The export
    // contract is a tree, not a DAG or a bag of partially reachable nodes.
    fn import(
        nodes: &[Node],
        id: usize,
        remaining: usize,
        seen: &mut [bool],
    ) -> Result<Self, String> {
        if id >= nodes.len() || seen[id] {
            return Err(format!("invalid or reused node {id}"));
        }
        seen[id] = true;
        let mut edges = Vec::new();
        for &child in &nodes[id].children {
            let next = remaining.checked_sub(1).ok_or("depth exceeded")?;
            let subtree = Self::import(nodes, child, next, seen)?;
            let token = &nodes[child].token;
            let mv = Move::from_usi(token)
                .filter(|m| m.to_usi() == *token)
                .ok_or_else(|| format!("invalid USI {token}"))?;
            edges.push((mv, subtree));
        }
        Ok(Self(edges))
    }

    // Give every node (including terminal positions) its own id. The RT
    // strict checker must validate the moves and every defence on each path.
    fn as_proof(&self, attacking: bool, dag: &mut ProofDag) -> Result<ProofId, String> {
        if attacking {
            let [(mv, child)] = self.0.as_slice() else {
                return Err("one mating attack required".into());
            };
            let id = child.as_proof(false, dag)?;
            Ok(dag.add_attack(*mv, id))
        } else if self.0.is_empty() {
            let id = ProofId(dag.nodes.len() as u32);
            dag.nodes.push(ProofDagNode::Mated);
            Ok(id)
        } else {
            let mut replies = Vec::new();
            for (mv, child) in &self.0 {
                replies.push((*mv, child.as_proof(true, dag)?));
            }
            Ok(dag.add_defend(replies))
        }
    }

    // RT's BoundedDisproofCertificate has crate-private dispatch entries.
    // Instead replay this explicit refutation tree, without hand dominance.
    fn refute(
        &self,
        board: &Board,
        remaining: usize,
        path: &mut Vec<Board>,
    ) -> Result<usize, String> {
        if path.contains(board) {
            return Err("revisit unsupported".into());
        }
        let attacking = path.len() % 2 == 0;
        let mut moves = if attacking {
            checking_moves(board)
        } else {
            let replies = legal_moves(board);
            if !in_check(board, board.turn) || replies.is_empty() {
                return Err("refutation must reach a checked defender with a reply".into());
            }
            replies
        };
        // A mated defender invalidates a refutation even at the horizon.
        let expected = if remaining == 0 {
            0
        } else if attacking {
            moves.len()
        } else {
            1
        };
        if self.0.len() != expected {
            return Err(format!("ply {}: expected {expected} edges", path.len()));
        }
        path.push(board.clone());
        let mut depth = 0;
        for (mv, child) in &self.0 {
            let index = moves
                .iter()
                .position(|m| m == mv)
                .ok_or_else(|| format!("illegal or duplicate {}", mv.to_usi()))?;
            moves.swap_remove(index);
            depth = depth.max(1 + child.refute(&board.apply(*mv), remaining - 1, path)?);
        }
        path.pop();
        Ok(depth)
    }
}

fn verify(sfen: &str, kind: &str, k: usize, nodes: &[Node]) -> Result<usize, String> {
    let fields: Vec<_> = sfen.split_whitespace().collect();
    if fields.len() != 4 || fields[3] != "1" || !sfen.is_ascii() || k > 13 {
        return Err("requires h0, K=0..13".into());
    }
    let atk = Board::from_sfen(sfen)?.turn;
    let board = Board::from_sfen_init(sfen, atk, DefenderHandMode::ComplementIfOmitted)?;
    if nodes.first().is_none_or(|n| n.token != "root") || nodes.len() >= u32::MAX as usize {
        return Err("invalid root or size".into());
    }
    let mut seen = vec![false; nodes.len()];
    let tree = Tree::import(nodes, 0, k, &mut seen)?;
    if seen.contains(&false) {
        return Err("unreachable node".into());
    }
    match kind {
        "mate" => {
            let mut dag = ProofDag {
                nodes: vec![],
                root: ProofId(0),
            };
            dag.root = tree.as_proof(true, &mut dag)?;
            // Contract B includes h0. A revisit is unsupported, never
            // evidence of failure under #222's fourfold repetition rule.
            match check_proof_dag_history_for(&board, &dag, atk, HistoryContract::ContractB) {
                HistoryVerdict::Accepted { upper_bound } if upper_bound <= k => Ok(upper_bound),
                HistoryVerdict::Revisit { .. } => Err("revisit unsupported".into()),
                _ => Err("invalid mating proof".into()),
            }
        }
        "refute" => tree.refute(&board, k, &mut vec![]),
        _ => Err("expected mate or refute".into()),
    }
}

// Only at the attacking frontier of an accepted tree, classify each
// legal check by the terminal predicate M. No recursive mate search.
fn finishes(nodes: &[Node], i: usize, board: &Board, attacking: bool, out: &mut serde_json::Value) {
    let children = &nodes[i].children;
    if attacking && (children.is_empty() || children.iter().any(|&j| nodes[j].children.is_empty()))
    {
        let mut checks = json!({});
        for mv in checking_moves(board) {
            let next = board.apply(mv);
            let b = (in_check(&next, next.turn) && legal_moves(&next).is_empty())
                .then(|| u8::from(next.hand(board.turn) == &[0; 7]));
            checks[mv.to_usi()] = json!(b);
        }
        out[i.to_string()] = checks;
    }
    for &j in children {
        let mv = Move::from_usi(&nodes[j].token).expect("verified move");
        finishes(nodes, j, &board.apply(mv), !attacking, out);
    }
}

fn main() -> Result<(), String> {
    let [sfen, kind, k]: [String; 3] = env::args()
        .skip(1)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "verify SFEN mate|refute K")?;
    let nodes: Vec<Node> =
        serde_json::from_reader(io::stdin().lock()).map_err(|e| e.to_string())?;
    let depth = verify(&sfen, &kind, k.parse().map_err(|_| "invalid K")?, &nodes)?;
    let atk = Board::from_sfen(&sfen)?.turn;
    let board = Board::from_sfen_init(&sfen, atk, DefenderHandMode::ComplementIfOmitted)?;
    let mut facts = json!({});
    finishes(&nodes, 0, &board, true, &mut facts);
    println!(
        "{}",
        json!({"verified":true,"depth":depth,"nodes":nodes.len(),"finishes":facts})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const ONE: &str = "4k4/9/4S4/9/9/9/9/9/9 b G 1";
    const GOLD: &str = "4k4/9/9/9/9/9/9/9/9 b G 1";
    fn node(token: &str, children: &[usize]) -> Node {
        Node {
            token: token.into(),
            children: children.to_vec(),
        }
    }

    #[test]
    fn defender_coverage_and_horizon() {
        let proof = [node("root", &[1]), node("G*5b", &[])];
        assert_eq!(verify(ONE, "mate", 1, &proof), Ok(1));
        assert!(verify(ONE, "mate", 0, &proof).is_err());
        // Without the protecting silver, Kx5b must be covered.
        assert!(verify(GOLD, "mate", 3, &proof).is_err());
        assert_eq!(verify(ONE, "refute", 0, &[node("root", &[])]), Ok(0));
    }

    #[test]
    fn every_check_once_and_one_evasion() {
        let mut nodes = vec![node("root", &[1, 2, 3, 4, 5])];
        for mv in ["G*4a", "G*6a", "G*4b", "G*5b", "G*6b"] {
            nodes.push(node(mv, &[]));
        }
        nodes[0].children.pop();
        assert!(verify(GOLD, "refute", 1, &nodes[..5]).is_err());
        nodes[0].children.push(5);
        assert_eq!(verify(GOLD, "refute", 1, &nodes), Ok(1));
        assert!(verify(GOLD, "refute", 2, &nodes).is_err());
        for i in 1..=5 {
            let capture = format!("5a{}", &nodes[i].token[2..]);
            nodes[i].children.push(i + 5);
            nodes.push(node(&capture, &[]));
        }
        assert_eq!(verify(GOLD, "refute", 2, &nodes), Ok(2));
        nodes[1].token = "G*6a".into();
        assert!(verify(GOLD, "refute", 2, &nodes).is_err());
    }

    #[test]
    fn mated_at_cutoff_is_not_refuted() {
        let board = Board::from_sfen(ONE).unwrap();
        let mut nodes = vec![node("root", &[])];
        for mv in checking_moves(&board) {
            let i = nodes.len();
            nodes[0].children.push(i);
            nodes.push(node(&mv.to_usi(), &[]));
        }
        assert!(verify(ONE, "refute", 1, &nodes).is_err());
    }

    #[test]
    fn malformed_trees() {
        for children in [&[0][..], &[2], &[1, 1], &[]] {
            let nodes = [node("root", children), node("G*5b", &[])];
            assert!(verify(ONE, "mate", 1, &nodes).is_err());
        }
    }
}

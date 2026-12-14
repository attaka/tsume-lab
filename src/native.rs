use rust_tsume::{
    board::{Board, DefenderHandMode, Move},
    control::Control,
    dfpn::{DfpnResult, DfpnSolver, SolveMode},
    movegen::{checking_moves, in_check, legal_moves},
    piece::Color,
    proof::{verify_proof_dag_strict, ProofDag, ProofDagNode, ProofId, VerifiedProof},
};
use serde::Serialize;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

pub const PIN: &str = "17ade61bc1b1dff13c93f2fedb0d809b4a9820ef";
const REPETITIONS: u8 = 4;

#[derive(Clone, Copy, Serialize)]
pub struct Limits {
    pub stage_ms: u64,
    pub search_visits: u64,
    pub verification_nodes: u64,
    pub tt_mb: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            stage_ms: 1_000,
            search_visits: 100_000,
            verification_nodes: 100_000,
            tt_mb: 16,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Defense {
    pub ply: usize,
    pub reply: String,
    pub remaining_upper_bound: usize,
}

#[derive(Debug, Serialize)]
pub struct Confirmation {
    pub defenses: Vec<Defense>,
    pub upper_bound: usize,
    pub pv: Vec<String>,
    pub dag_nodes: usize,
    pub verifier_nodes: u64,
    pub history_nodes: u64,
}

#[derive(Serialize)]
pub struct Report {
    pub rt_commit: &'static str,
    pub input_sfen: String,
    pub root_sfen: String,
    pub defender_hand: &'static str,
    pub model: &'static str,
    pub repetition_count: u8,
    pub limits: Limits,
    pub search_status: &'static str,
    pub search_pv: Vec<String>,
    pub search_visits: u64,
    pub search_nodes: usize,
    pub search_us: u128,
    pub verification_us: u128,
    pub forced_mate: &'static str,
    pub shortest: &'static str,
    pub work_judgment: &'static str,
    pub stop_reason: Option<String>,
    pub proof: Option<Confirmation>,
}

pub fn analyze(sfen: &str, complement: bool, limits: Limits) -> Result<Report, String> {
    // RT treats the SFEN move number as metadata. Each analysis starts at h₀ = [s₀].
    let fields: Vec<_> = sfen.split_whitespace().collect();
    if fields.len() != 4 || !fields[3].parse::<u64>().is_ok_and(|n| n > 0) {
        return Err("SFEN は4項目で指定し、手数欄は正の整数にしてください。".into());
    }
    // The pinned parser silently drops a dangling count or promotion marker
    // and interprets a zero hand count as one. Reject ambiguous input first.
    let [layout, _, hands, number] = fields[..] else {
        unreachable!()
    };
    if layout.contains('0')
        || layout.as_bytes().windows(2).any(|w| {
            (w[0] == b'+' && !w[1].is_ascii_alphabetic())
                || (w[0].is_ascii_digit() && w[1].is_ascii_digit())
        })
        || layout.ends_with('+')
        || hands.ends_with(|c: char| c.is_ascii_digit())
        || hands
            .split(|c: char| !c.is_ascii_digit())
            .any(|n| n.starts_with('0'))
        || !number.bytes().all(|b| b.is_ascii_digit())
    {
        return Err("SFEN の盤面・持駒・手数欄の表記が不正です。".into());
    }
    let sfen = fields.join(" ");
    let attacker = Board::from_sfen(&sfen)?.turn;
    let (mode, mode_label) = if complement {
        (
            DefenderHandMode::ComplementIfOmitted,
            "complement_if_omitted",
        )
    } else {
        (DefenderHandMode::Explicit, "explicit")
    };
    let board = Board::from_sfen_init(&sfen, attacker, mode)?;
    let duration = Duration::from_millis(limits.stage_ms);
    let mut solver = DfpnSolver::new(limits.search_visits);
    solver.set_use_tt_engine(true);
    solver.set_tt_mb(limits.tt_mb);
    solver.set_solve_mode(SolveMode::ProofDagOnly);

    let search_start = Instant::now();
    solver.set_cancellation(None, Some(search_start + duration));
    let (search_status, search_pv, search_visits, search_nodes) = match solver.solve(&board) {
        DfpnResult::Mate {
            pv, visits, nodes, ..
        } => ("mate", usi(&pv), visits, nodes),
        DfpnResult::NoMate { visits, nodes } => ("no_mate", Vec::new(), visits, nodes),
        DfpnResult::Unknown { visits, nodes } => ("unknown", Vec::new(), visits, nodes),
    };
    let search_us = search_start.elapsed().as_micros();
    let verification_start = Instant::now();
    let (proof, stop_reason) = match (search_status, solver.last_proof_dag()) {
        ("mate", Some(dag)) => match confirm(
            &board,
            dag,
            &mut Control::new(
                None,
                Some(verification_start + duration),
                Some(limits.verification_nodes),
            ),
        ) {
            Ok(proof) => (Some(proof), None),
            Err(reason) => (None, Some(reason)),
        },
        ("mate", None) => (None, Some("proof_dag_unavailable".into())),
        ("no_mate", _) => (None, Some("disproof_certificate_unavailable".into())),
        _ => (None, Some("rt_unknown_without_stop_detail".into())),
    };
    Ok(Report {
        rt_commit: PIN,
        input_sfen: sfen,
        root_sfen: board.to_sfen(),
        defender_hand: mode_label,
        model: "L0_unit_cost_initial_history_root_only",
        repetition_count: REPETITIONS,
        limits,
        search_status,
        search_pv,
        search_visits,
        search_nodes,
        search_us,
        verification_us: verification_start.elapsed().as_micros(),
        forced_mate: if proof.is_some() { "proved" } else { "unknown" },
        shortest: "unknown",
        work_judgment: "unknown",
        stop_reason,
        proof,
    })
}

fn usi(moves: &[Move]) -> Vec<String> {
    moves.iter().map(Move::to_usi).collect()
}

fn confirm(board: &Board, dag: &ProofDag, ctl: &mut Control<'_>) -> Result<Confirmation, String> {
    let VerifiedProof {
        upper_bound,
        pv,
        visited_nodes,
        ..
    } = verify_proof_dag_strict(board, dag, board.turn, ctl)
        .map_err(|reason| format!("proof_check_stopped:{reason:?}"))?
        .ok_or("rt_proof_rejected")?;
    let before = ctl.nodes_used();
    let mut audit = PathAudit {
        attacker: board.turn,
        dag,
        history: HashMap::new(),
        pv: &pv,
        defenses: Vec::new(),
    };
    let bound = audit.check_paths(board, dag.root, Some(0), ctl)?;
    ctl.check_now()
        .map_err(|reason| format!("history_check_stopped:{reason:?}"))?;
    if bound != upper_bound || pv.len() != bound {
        return Err("proof_bound_mismatch".into());
    }
    audit.defenses.sort_by_key(|d| d.ply);
    Ok(Confirmation {
        defenses: audit.defenses,
        upper_bound,
        pv: usi(&pv),
        dag_nodes: dag.len(),
        verifier_nodes: visited_nodes,
        history_nodes: ctl.nodes_used() - before,
    })
}

struct PathAudit<'a> {
    attacker: Color,
    dag: &'a ProofDag,
    history: HashMap<String, u8>,
    pv: &'a [Move],
    defenses: Vec<Defense>,
}

impl PathAudit<'_> {
    fn check_paths(
        &mut self,
        board: &Board,
        id: ProofId,
        on_line: Option<usize>,
        ctl: &mut Control<'_>,
    ) -> Result<usize, String> {
        let attacker = self.attacker;
        let dag = self.dag;
        ctl.step()
            .map_err(|reason| format!("history_check_stopped:{reason:?}"))?;
        let sfen = board.to_sfen();
        let key = sfen
            .rsplit_once(' ')
            .expect("RT serializes the move number")
            .0
            .to_owned();
        let visits = self.history.entry(key.clone()).or_default();
        *visits += 1;
        // All attacker moves on this path are checked below. Thus all intervening
        // defender-to-move positions are in check, as required by #222 §4.
        if *visits == REPETITIONS {
            return Err("proof_path_reaches_perpetual_check".into());
        }

        let bound = match &dag.nodes[id.0 as usize] {
            ProofDagNode::Attack { mv, child }
                if board.turn == attacker && checking_moves(board).contains(mv) =>
            {
                if on_line.is_some_and(|i| self.pv.get(i) != Some(mv)) {
                    return Err("proof_line_attack_mismatch".into());
                }
                1 + self.check_paths(&board.apply(*mv), *child, on_line.map(|i| i + 1), ctl)?
            }
            ProofDagNode::Defend { replies }
                if board.turn != attacker && in_check(board, board.turn) =>
            {
                let legal = legal_moves(board);
                if legal.is_empty()
                    || legal.len() != replies.len()
                    || legal
                        .iter()
                        .any(|mv| !replies.iter().any(|(reply, _)| reply == mv))
                {
                    return Err("proof_defense_coverage_mismatch".into());
                }
                let mut longest = 0;
                let mut selected = None;
                for (mv, child) in replies {
                    let next = on_line
                        .filter(|&i| self.pv.get(i) == Some(mv))
                        .map(|i| i + 1);
                    let remaining = self.check_paths(&board.apply(*mv), *child, next, ctl)?;
                    if let Some(i) = on_line {
                        self.defenses.push(Defense {
                            ply: i + 1,
                            reply: mv.to_usi(),
                            remaining_upper_bound: remaining,
                        });
                        if next.is_some() {
                            selected = Some(remaining);
                        }
                    }
                    longest = longest.max(remaining);
                }
                if on_line.is_some() && selected != Some(longest) {
                    return Err("proof_line_defense_mismatch".into());
                }
                1 + longest
            }
            ProofDagNode::Mated
                if board.turn != attacker
                    && in_check(board, board.turn)
                    && legal_moves(board).is_empty() =>
            {
                0
            }
            _ => return Err("proof_position_mismatch".into()),
        };

        let visits = self.history.get_mut(&key).expect("active position");
        *visits -= 1;
        if *visits == 0 {
            self.history.remove(&key);
        }
        Ok(bound)
    }
}

#[cfg(test)]
#[path = "native_tests.rs"]
mod tests;

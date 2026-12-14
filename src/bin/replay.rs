// Independent observations from rust-tsume. No solver or composition policy.
use rust_tsume::{
    board::{Board, DefenderHandMode},
    movegen::{captures_on, in_check, is_mated, legal_moves},
    mudaai::{is_interposition, is_mate_modulo_checked},
};
use serde_json::json;
use std::env;

fn main() -> Result<(), String> {
    let mut args = env::args().skip(1).peekable();
    let compare_modulo = args.next_if_eq("--modulo-terminal").is_some();
    let root = args.next().ok_or("missing SFEN")?;
    let attack = Board::from_sfen(&root)?.turn;
    let mut board = Board::from_sfen_init(&root, attack, DefenderHandMode::ComplementIfOmitted)?;
    let mut frames = Vec::new();
    loop {
        let legal = legal_moves(&board);
        let checked = in_check(&board, board.turn);
        if board.turn != attack && !checked {
            return Err("攻方が王手していない".into());
        }
        frames.push(json!({
            "checked": checked,
            "sfen": board.to_sfen(),
            "legal": legal.iter().map(|m| m.to_usi()).collect::<Vec<_>>()
        }));
        let Some(token) = args.next() else { break };
        let mv = legal
            .into_iter()
            .find(|m| m.to_usi() == token)
            .ok_or_else(|| format!("{}手目 {} は非合法", frames.len(), token))?;
        board = board.apply(mv);
    }
    if compare_modulo {
        if board.turn == attack {
            return Err("受方の王手局面が必要".into());
        }
        let terminal = is_mate_modulo_checked(&board);
        let mut replies = serde_json::Map::new();
        if terminal == Some(true) {
            for mv in legal_moves(&board) {
                if !is_interposition(&board, mv) {
                    return Err("無駄合比較の応手不一致".into());
                }
                let next = board.apply(mv);
                let witness = captures_on(&next, mv.to).into_iter().find_map(|cap| {
                    let after = next.apply(cap);
                    (in_check(&after, after.turn) && is_mate_modulo_checked(&after) == Some(true))
                        .then(|| json!({"capture": cap.to_usi(), "strict_mate": is_mated(&after)}))
                });
                replies.insert(mv.to_usi(), json!(witness));
            }
        }
        println!("{}", json!({"terminal": terminal, "replies": replies}));
    } else {
        println!("{}", json!(frames));
    }
    Ok(())
}

use rust_tsume::board::{Board, Move};
use rust_tsume::movegen::legal_moves;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct Replay {
    sfen: String,
    moves: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum Validation {
    Valid { ply: usize },
    Invalid { ply: usize, reason: String },
}

pub fn validate(replay: &Replay) -> Validation {
    let mut board = match Board::from_sfen(&replay.sfen) {
        Ok(board) => board,
        Err(reason) => return Validation::Invalid { ply: 0, reason },
    };
    if let Err(error) = board.validate_init(board.turn) {
        return Validation::Invalid {
            ply: 0,
            reason: error.to_string(),
        };
    }

    for (index, token) in replay.moves.iter().enumerate() {
        let Some(mv) = Move::from_usi(token).filter(|mv| legal_moves(&board).contains(mv)) else {
            return Validation::Invalid {
                ply: index + 1,
                reason: "rust-tsume の合法手に含まれません。".into(),
            };
        };
        board = board.apply(mv);
    }

    Validation::Valid {
        ply: replay.moves.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "4k4/9/1p3s3/5P3/9/9/9/9/4K4 b - 1";

    fn check(sfen: &str, moves: &str) -> Validation {
        validate(&Replay {
            sfen: sfen.into(),
            moves: moves.split_whitespace().map(str::to_owned).collect(),
        })
    }

    #[test]
    fn carries_captures_promotions_and_hands_through_the_whole_replay() {
        assert_eq!(
            check(SAMPLE, "4d4c+ 8c8d S*3c 5a4a"),
            Validation::Valid { ply: 4 }
        );
        assert!(matches!(
            check(SAMPLE, "4d4c+ 8c8d P*3c 5a4a"),
            Validation::Invalid { ply: 3, .. }
        ));
    }

    #[test]
    fn rejects_the_first_illegal_move() {
        assert!(matches!(
            check(SAMPLE, "4d4b+ 8c8d S*3c"),
            Validation::Invalid { ply: 1, .. }
        ));
    }

    #[test]
    fn uses_the_engine_for_kingless_tsume_and_pawn_drop_mate() {
        assert_eq!(
            check("4k4/9/9/9/9/9/9/9/9 b G 1", "G*5b"),
            Validation::Valid { ply: 1 }
        );
        assert!(matches!(
            check("3lkl3/3p1p3/4G4/9/9/9/9/9/9 b P 1", "P*5b"),
            Validation::Invalid { ply: 1, .. }
        ));
        assert_eq!(
            check("3gkl3/3p1p3/4G4/9/9/9/9/9/9 b P 1", "P*5b"),
            Validation::Valid { ply: 1 }
        );
    }

    #[test]
    fn rejects_invalid_initial_positions() {
        for sfen in ["9/9 b - 1", "4k4/9/9/9/9/9/9/9/9 b 20P 1"] {
            assert!(matches!(
                check(sfen, ""),
                Validation::Invalid { ply: 0, .. }
            ));
        }
    }
}

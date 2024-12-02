use std::collections::HashMap;

use crate::commitment::CommitmentScheme;
use crate::model::{Piece, Rank};
use crate::protocol::ProtocolConnection;
use crate::state::Position;

#[derive(Default)]
pub struct GameState<CS: CommitmentScheme> {
    pieces: HashMap<Position, Piece<CS>>,
}

impl<CS: CommitmentScheme> GameState<CS> {
    pub fn new(pieces: HashMap<Position, Piece<CS>>) -> Self {
        GameState { pieces }
    }

    pub fn piece_at(&self, position: &Position) -> Option<&Piece<CS>> {
        self.pieces.get(position)
    }

    pub fn pieces_left(&self) -> usize {
        self.pieces.len()
    }

    /// Perform a move.
    pub fn perform_move(
        &mut self,
        origin: Position,
        destination: Position,
    ) -> Result<(), GameError> {
        let piece_at_origin = self.pieces.get(&origin);
        match piece_at_origin {
            None => Err(GameError::NoPieceAtOrigin),
            Some(Piece::Enemy { .. }) => Err(GameError::EnemyPieceMoved),
            Some(Piece::Friendly {
                rank: Rank::Flag, ..
            }) => Err(GameError::ImmobilePieceMoved),
            Some(Piece::Friendly {
                rank: Rank::Bomb, ..
            }) => Err(GameError::ImmobilePieceMoved),
            Some(_) => {
                let x = self
                    .pieces
                    .remove(&origin)
                    .ok_or(GameError::NoPieceAtOrigin)?;

                match self.pieces.insert(destination, x) {
                    None => Ok(()),
                    Some(_) => Ok(()),
                }
            }
        }
    }
}

pub enum GameError {
    NoPieceAtOrigin,
    ImmobilePieceMoved,
    EnemyPieceMoved,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Rank::Captain;
    use crate::state::test_tools::default_game_state;

    #[test]
    fn can_move_captain() {
        let (mut state, conn) = default_game_state().unwrap();

        let res = state.pieces.get(&(0, 3));
        assert!(
            matches!(res, Some(Piece::Friendly { rank: Captain, .. }),),
            "expected friendly captain, got {:?}",
            res
        );
        assert!(state.pieces.get(&(0, 4)).is_none());

        assert!(state.perform_move((0, 3), (0, 4)).is_ok());
        assert!(state.pieces.get(&(0, 3)).is_none());
        assert!(matches!(
            state.pieces.get(&(0, 4)),
            Some(Piece::Friendly { rank: Captain, .. })
        ));
    }

    #[test]
    fn cannot_move_bomb() {
        let (mut state, _) = default_game_state().unwrap();

        // Move Scout up
        assert!(state.perform_move((1, 3), (1, 4)).is_ok());
        // Move Sergeant up
        assert!(state.perform_move((1, 2), (1, 3)).is_ok());
        // Move Bomb up
        assert!(matches!(
            state.perform_move((1, 1), (1, 2)),
            Err(GameError::ImmobilePieceMoved)
        ));
    }

    #[test]
    fn cannot_move_enemy() {
        let (mut state, _) = default_game_state().unwrap();

        assert!(matches!(
            state.perform_move((0, 6), (0, 5)),
            Err(GameError::EnemyPieceMoved)
        ));
    }

    #[test]
    fn cannot_move_nothing() {
        let (mut state, _) = default_game_state().unwrap();

        assert!(matches!(
            state.perform_move((0, 4), (0, 5)),
            Err(GameError::NoPieceAtOrigin),
        ))
    }
}

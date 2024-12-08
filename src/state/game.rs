use std::collections::HashMap;

use crate::commitment::CommitmentScheme;
use crate::model::Rank;
use crate::state::{Piece, Position};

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

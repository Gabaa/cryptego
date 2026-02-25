//! Game state and logic.

use std::{collections::HashMap, error::Error};

use cryptego_commit::CommitmentScheme;

use crate::{
    model::{Piece, Position, Rank},
    protocol::setup::SetupOutput,
};

/// Holds the game state
pub struct GameState<CS: CommitmentScheme> {
    pp: CS::PublicParameters,
    opponent_pp: CS::PublicParameters,
    pieces: HashMap<Position, Piece<CS>>,
}

impl<CS: CommitmentScheme> GameState<CS> {
    pub fn from_setup_output(setup_output: SetupOutput<CS>) -> Self {
        GameState {
            pp: setup_output.pp,
            opponent_pp: setup_output.opponent_pp,
            pieces: setup_output.piece_map,
        }
    }

    pub fn piece_at(&self, position: Position) -> Option<&Piece<CS>> {
        self.pieces.get(&position)
    }

    pub fn is_move_legal(&self, origin: Position, destination: Position) -> bool {
        todo!()
    }

    pub fn open_move(&mut self, position: Position, can_move: bool) -> Result<(), Box<dyn Error>> {
        todo!()
    }

    pub fn open_rank(&mut self, position: Position, rank: Rank) -> Result<(), Box<dyn Error>> {
        todo!()
    }

    pub fn apply_move(
        &mut self,
        origin: Position,
        destination: Position,
    ) -> Result<(), Box<dyn Error>> {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /* TODO api design
     *
     * - the protocol will be calling into this, transport, and commitment library
     * - holds the whole game state (including commitments)
     * - remembers which commitments are open and which are closed
     * - needs some commitments to be opened to validate moves
     *   - either make methods to open commitments before applying move
     *   - or pass the necessary data into the method somehow
     * - methods that open should take the value and randomness
     * - battles are moves into enemy spaces, return battle data from apply_move
     *
     * Protocol goes:
     *
     * if game_state.is_move_legal(move) {
     *   transport.send(move)
     *   game_state.open(move)
     * }
     *
     * On receive:
     * move = transport.recv()
     * move_opening = transport.recv()
     * game_state.open(move_opening)
     */

    // TODO create mock commitment scheme

    /* TODO test list
     * - moves are illegal when not in turn
     * - moves are legal when in turn
     * - after battle, winner rank is available in state
     * - cannot move into water
     * - cannot move over water as scout
     * - cannot move more than one space as non-scout
     * - can move more than one space as scout
     * - cannot move as bomb or flag
     * - cannot move over pieces as scout
     * - cannot move into friendly space
     * - win when flag is captured
     */

    #[test]
    fn moves_are_illegal_when_not_in_turn() {
        // let mut game_state = GameState::new();
        // game_state.is_move_legal(origin, destination);
        todo!()
    }
}

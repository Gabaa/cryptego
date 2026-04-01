//! Game state and logic.

use std::{collections::HashMap, error::Error};

use cryptego_commit::{AdditiveCommitmentScheme, CommitmentScheme};

use crate::{
    model::{Piece, Position, Rank},
    protocol::{play::PlayError, setup::SetupOutput, Protocol},
    transport::Transport,
};

/// The main entrypoint for a live game.
///
/// - Sends and receives messages (delegating to the protocol).
/// - Maintains state (in context objects).
/// - Checks move validity.
pub struct GameEngine<CS: CommitmentScheme, T: Transport<CS>> {
    protocol: Protocol<CS, T>,
    commit_ctx: CommitmentContext<CS>,
    game_ctx: GameContext<CS>,
}

impl<CS: AdditiveCommitmentScheme, T: Transport<CS>> GameEngine<CS, T> {
    pub fn new(protocol: Protocol<CS, T>, setup_output: SetupOutput<CS>, is_my_turn: bool) -> Self {
        GameEngine {
            protocol,
            commit_ctx: CommitmentContext {
                pp_own: setup_output.pp,
                pp_peer: setup_output.opponent_pp,
            },
            game_ctx: GameContext {
                is_my_turn,
                pieces: setup_output.piece_map,
            },
        }
    }

    pub fn piece_at(&self, position: Position) -> Option<&Piece<CS>> {
        self.game_ctx.pieces.get(&position)
    }

    pub fn is_move_legal(
        &self,
        origin: Position,
        destination: Position,
    ) -> Result<(), MoveLegalityError> {
        if !self.game_ctx.is_my_turn {
            return Err(MoveLegalityError::NotInTurn);
        }

        let piece_at_origin = match self.game_ctx.pieces.get(&origin) {
            Some(piece) => piece,
            None => return Err(MoveLegalityError::NoPieceAtOrigin),
        };

        let piece_to_move = match piece_at_origin {
            Piece::Friendly(friendly_piece) => friendly_piece,
            Piece::Enemy(_) => return Err(MoveLegalityError::CannotMoveEnemyPiece),
        };

        Ok(())
    }

    pub fn open_move(&mut self, position: Position, can_move: bool) -> Result<(), Box<dyn Error>> {
        todo!()
    }

    pub fn open_rank(&mut self, position: Position, rank: Rank) -> Result<(), Box<dyn Error>> {
        todo!()
    }

    pub fn apply_move(&mut self, origin: Position, destination: Position) -> Result<(), MoveError> {
        self.is_move_legal(origin, destination)?;

        if let Some(piece) = self.game_ctx.pieces.remove(&origin) {
            self.game_ctx.pieces.insert(destination, piece);
        }

        self.game_ctx.is_my_turn = false;

        Ok(())
    }

    /// Check if the peer has made a move.
    ///
    /// Returns `Ok(())` if the peer has made a move and it has been successfully processed in this
    /// call, and returns `Err(..)` otherwise.
    pub fn poll_peer_move(&mut self) -> Result<(), PollPeerMoveError> {
        if self.game_ctx.is_my_turn {
            return Err(PollPeerMoveError::PeerNotInTurn);
        }

        match self.protocol.receive_move() {
            Ok(_move_output) => {
                // TODO!!!

                Ok(())
            }
            Err(PlayError::NoMessageReceived) => Err(PollPeerMoveError::NoPeerMove),
            Err(err) => todo!("{:?}", err),
        }
    }
}

/// Context for handling commitments.
#[derive(Debug)]
pub struct CommitmentContext<CS: CommitmentScheme> {
    pp_own: CS::PublicParameters,
    pp_peer: CS::PublicParameters,
}

/// Current game state.
#[derive(Debug)]
pub struct GameContext<CS: CommitmentScheme> {
    is_my_turn: bool,
    pieces: HashMap<Position, Piece<CS>>,
}

#[derive(Debug, thiserror::Error)]
pub enum MoveLegalityError {
    #[error("cannot move out of turn")]
    NotInTurn,
    #[error("cannot move enemy pieces")]
    CannotMoveEnemyPiece,
    #[error("no piece at origin")]
    NoPieceAtOrigin,
}

#[derive(Debug, thiserror::Error)]
pub enum MoveError {
    #[error("illegal move")]
    IllegalMove(#[from] MoveLegalityError),
}

#[derive(Debug, thiserror::Error)]
pub enum PollPeerMoveError {
    #[error("no peer move available")]
    NoPeerMove,
    #[error("peer is not in turn")]
    PeerNotInTurn,
}

#[cfg(test)]
mod tests {
    use std::{
        borrow::Cow,
        collections::VecDeque,
        sync::{Arc, Mutex},
    };

    use crate::{
        model::{EnemyPiece, FriendlyPiece},
        testutils::{enemy_piece, friendly_piece, make_setup_output, TestTransport},
    };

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

    /* TODO test list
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
        let mut game_state = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: Arc::new(Mutex::new(VecDeque::new())),
            }),
            make_setup_output([
                (Position(0, 0), friendly_piece(Rank::Major)),
                (Position(0, 1), friendly_piece(Rank::Flag)),
                (Position(9, 0), enemy_piece(Rank::Major)),
                (Position(9, 1), enemy_piece(Rank::Flag)),
            ]),
            false,
        );
        assert!(matches!(
            game_state.is_move_legal(Position(0, 0), Position(1, 0)),
            Err(MoveLegalityError::NotInTurn)
        ));
        assert!(matches!(
            game_state.apply_move(Position(0, 0), Position(1, 0)),
            Err(MoveError::IllegalMove(MoveLegalityError::NotInTurn))
        ));
    }

    #[test]
    fn moves_can_be_legal_when_in_turn() {
        let mut game_state = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: Arc::new(Mutex::new(VecDeque::new())),
            }),
            make_setup_output([
                (Position(0, 0), friendly_piece(Rank::Major)),
                (Position(0, 1), friendly_piece(Rank::Flag)),
                (Position(9, 0), enemy_piece(Rank::Major)),
                (Position(9, 1), enemy_piece(Rank::Flag)),
            ]),
            true,
        );

        assert!(matches!(
            game_state.is_move_legal(Position(0, 0), Position(1, 0)),
            Ok(())
        ));

        assert!(matches!(
            game_state.apply_move(Position(0, 0), Position(1, 0)),
            Ok(())
        ));

        assert!(game_state.piece_at(Position(0, 0)).is_none());
        assert!(matches!(
            game_state.piece_at(Position(1, 0)),
            Some(Piece::Friendly(FriendlyPiece {
                rank: Rank::Major,
                ..
            }))
        ));
        assert!(!game_state.game_ctx.is_my_turn);
    }

    #[test]
    fn moving_nothing_is_illegal() {
        let mut game_state = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: Arc::new(Mutex::new(VecDeque::new())),
            }),
            make_setup_output([
                (Position(0, 0), friendly_piece(Rank::Major)),
                (Position(0, 1), friendly_piece(Rank::Flag)),
                (Position(9, 0), enemy_piece(Rank::Major)),
                (Position(9, 1), enemy_piece(Rank::Flag)),
            ]),
            true,
        );

        assert!(matches!(
            game_state.is_move_legal(Position(2, 0), Position(3, 0)),
            Err(MoveLegalityError::NoPieceAtOrigin)
        ));

        assert!(matches!(
            game_state.apply_move(Position(2, 0), Position(3, 0)),
            Err(MoveError::IllegalMove(MoveLegalityError::NoPieceAtOrigin))
        ));

        assert!(game_state.piece_at(Position(2, 0)).is_none());
        assert!(game_state.piece_at(Position(3, 0)).is_none());
        assert!(game_state.game_ctx.is_my_turn);
    }

    #[test]
    fn moving_enemy_pieces_is_illegal() {
        let mut game_state = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: Arc::new(Mutex::new(VecDeque::new())),
            }),
            make_setup_output([
                (Position(0, 0), friendly_piece(Rank::Major)),
                (Position(0, 1), friendly_piece(Rank::Flag)),
                (Position(9, 0), enemy_piece(Rank::Major)),
                (Position(9, 1), enemy_piece(Rank::Flag)),
            ]),
            true,
        );

        assert!(matches!(
            game_state.is_move_legal(Position(9, 0), Position(8, 0)),
            Err(MoveLegalityError::CannotMoveEnemyPiece)
        ));

        assert!(matches!(
            game_state.apply_move(Position(9, 0), Position(8, 0)),
            Err(MoveError::IllegalMove(
                MoveLegalityError::CannotMoveEnemyPiece
            ))
        ));

        assert!(matches!(
            game_state.piece_at(Position(9, 0)),
            Some(Piece::Enemy(EnemyPiece { .. }))
        ));
        assert!(game_state.piece_at(Position(8, 0)).is_none());
        assert!(game_state.game_ctx.is_my_turn);
    }

    #[test]
    fn peer_can_have_move_when_in_turn() {
        let message_queue = Arc::new(Mutex::new(VecDeque::new()));
        let mut game_state = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: message_queue.clone(),
            }),
            make_setup_output([
                (Position(0, 0), friendly_piece(Rank::Major)),
                (Position(0, 1), friendly_piece(Rank::Flag)),
                (Position(9, 0), enemy_piece(Rank::Major)),
                (Position(9, 1), enemy_piece(Rank::Flag)),
            ]),
            false,
        );

        assert!(!game_state.game_ctx.is_my_turn);

        assert!(matches!(
            game_state.poll_peer_move(),
            Err(PollPeerMoveError::NoPeerMove)
        ));

        message_queue
            .lock()
            .unwrap()
            .push_back(crate::transport::Message::Move(Cow::Owned((
                Position(9, 0),
                Position(8, 0),
            ))));

        assert!(matches!(game_state.poll_peer_move(), Ok(())));

        assert!(game_state.piece_at(Position(9, 0)).is_none());
        assert!(matches!(
            game_state.piece_at(Position(8, 0)),
            Some(Piece::Enemy(EnemyPiece { .. }))
        ));
        assert!(game_state.game_ctx.is_my_turn);
    }

    #[test]
    fn peer_cannot_have_move_when_not_in_turn() {
        let mut game_state = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: Arc::new(Mutex::new(VecDeque::new())),
            }),
            make_setup_output([
                (Position(0, 0), friendly_piece(Rank::Major)),
                (Position(0, 1), friendly_piece(Rank::Flag)),
                (Position(9, 0), enemy_piece(Rank::Major)),
                (Position(9, 1), enemy_piece(Rank::Flag)),
            ]),
            true,
        );

        assert!(matches!(
            game_state.poll_peer_move(),
            Err(PollPeerMoveError::PeerNotInTurn)
        ));
    }
}

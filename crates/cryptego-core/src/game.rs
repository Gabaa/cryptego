//! Game state and logic.

use std::collections::HashMap;

use strum::Display;

use crate::{
    commit::{AdditiveCommitmentScheme, CommitmentScheme},
    model::{BattleOutcome, Piece, Position},
    protocol::{
        play::{MoveOutput, PlayError, PlayOutput},
        setup::SetupOutput,
        Protocol,
    },
    transport::Transport,
};

/// The main entrypoint for a live game.
///
/// - Sends and receives messages (delegating to the protocol).
/// - Maintains state (in context objects).
/// - Checks move validity.
#[derive(Debug)]
pub struct GameEngine<CS: CommitmentScheme, T: Transport<CS>> {
    protocol: Protocol<CS, T>,
    commit_ctx: CommitmentContext<CS>,
    game_ctx: GameContext<CS>,
}

impl<CS: AdditiveCommitmentScheme, T: Transport<CS>> GameEngine<CS, T> {
    pub fn new(protocol: Protocol<CS, T>, setup_output: SetupOutput<CS>) -> Self {
        let player_in_turn = if setup_output.is_starting_player {
            Player::Local
        } else {
            Player::Peer
        };

        GameEngine {
            protocol,
            commit_ctx: CommitmentContext {
                pp_own: setup_output.pp_own,
                pp_peer: setup_output.pp_peer,
            },
            game_ctx: GameContext {
                player_in_turn,
                pieces: setup_output.piece_map,
            },
        }
    }

    pub fn piece_at(&self, position: Position) -> Option<&Piece<CS>> {
        self.game_ctx.pieces.get(&position)
    }

    pub fn is_move_legal(
        &self,
        acting_player: Player,
        origin: Position,
        _destination: Position,
    ) -> Result<(), GameError> {
        if acting_player != self.game_ctx.player_in_turn {
            return Err(GameError::NotInTurn(acting_player));
        }

        let piece_at_origin = match self.game_ctx.pieces.get(&origin) {
            Some(piece) => piece,
            None => return Err(GameError::NoPieceAtOrigin),
        };

        match (piece_at_origin, acting_player) {
            (Piece::Friendly(_), Player::Local) => {
                // OK
            }
            (Piece::Enemy(_), Player::Peer) => {
                // OK
            }
            _ => return Err(GameError::CannotMoveEnemyPiece(acting_player)),
        };

        Ok(())
    }

    pub async fn move_piece(
        &mut self,
        origin: Position,
        destination: Position,
    ) -> Result<(), GameError> {
        self.is_move_legal(Player::Local, origin, destination)?;

        let piece = match self.game_ctx.pieces.remove(&origin) {
            Some(piece) => piece,
            None => return Err(GameError::NoPieceAtOrigin),
        };

        let origin_piece = match &piece {
            Piece::Friendly(friendly_piece) => friendly_piece,
            Piece::Enemy(_) => return Err(GameError::CannotMoveEnemyPiece(Player::Local)),
        };
        let destination_piece = match self.game_ctx.pieces.get_mut(&destination) {
            Some(Piece::Enemy(enemy_piece)) => Some(enemy_piece),
            Some(Piece::Friendly(_)) => {
                return Err(GameError::CannotMoveIntoOwnPiece(Player::Local))
            }
            None => None,
        };
        let play_output = self
            .protocol
            .perform_move(
                origin,
                destination,
                origin_piece,
                destination_piece.as_deref(),
                &self.commit_ctx.pp_peer,
            )
            .await?;

        match play_output {
            PlayOutput::Move
            | PlayOutput::Battle {
                outcome: BattleOutcome::Win,
                ..
            } => {
                self.game_ctx.pieces.insert(destination, piece);
            }
            PlayOutput::Battle {
                outcome: BattleOutcome::Draw,
                ..
            } => {
                self.game_ctx.pieces.remove(&destination);
            }
            PlayOutput::Battle {
                outcome: BattleOutcome::Lose,
                enemy_rank,
            } => {
                if let Some(enemy_piece) = destination_piece {
                    enemy_piece.rank = Some(enemy_rank);
                };
            }
        }

        self.game_ctx.player_in_turn = Player::Peer;

        Ok(())
    }

    /// Check if the peer has made a move.
    ///
    /// Returns `Ok(())` if the peer has made a move and it has been successfully processed in this
    /// call, and returns `Err(..)` otherwise.
    pub async fn wait_for_peer_move(&mut self) -> Result<(), GameError> {
        if self.game_ctx.player_in_turn != Player::Peer {
            return Err(GameError::NotInTurn(Player::Peer));
        }

        let MoveOutput {
            origin,
            destination,
        } = self.protocol.receive_move().await?;

        let enemy_piece = match self.game_ctx.pieces.get(&origin) {
            Some(Piece::Enemy(piece)) => Ok(piece),
            Some(Piece::Friendly(_)) => Err(GameError::CannotMoveEnemyPiece(Player::Peer)),
            None => Err(GameError::NoPieceAtOrigin),
        }?;

        let is_piece_movable = self
            .protocol
            .recv_move_opening(&self.commit_ctx.pp_peer, enemy_piece)
            .await?;
        if !is_piece_movable {
            return Err(GameError::CannotMoveUnmovablePiece);
        }

        match self.game_ctx.pieces.get(&destination) {
            Some(destination_piece) => match destination_piece {
                Piece::Friendly(friendly_piece) => {
                    let friendly_rank = friendly_piece.rank;
                    let enemy_rank = self
                        .protocol
                        .recv_rank_opening(&self.commit_ctx.pp_peer, enemy_piece)
                        .await?;
                    self.protocol.open_rank(friendly_piece).await?;

                    match enemy_rank.wins_battle_against(friendly_rank) {
                        Some(BattleOutcome::Win) => {
                            // Remove friendly piece.
                            let piece = self.game_ctx.pieces.remove(&origin).unwrap();
                            self.game_ctx.pieces.insert(destination, piece);
                            Ok(())
                        }
                        Some(BattleOutcome::Draw) => {
                            // Remove both pieces.
                            self.game_ctx.pieces.remove(&origin);
                            self.game_ctx.pieces.remove(&destination);
                            Ok(())
                        }
                        Some(BattleOutcome::Lose) => {
                            // Remove enemy piece.
                            self.game_ctx.pieces.remove(&origin);
                            Ok(())
                        }
                        None => todo!("cannot attack"),
                    }
                }
                Piece::Enemy(_) => Err(GameError::CannotMoveIntoOwnPiece(Player::Peer)),
            },
            None => {
                self.apply_peer_move(origin, destination)?;
                Ok(())
            }
        }
    }

    fn apply_peer_move(
        &mut self,
        origin: Position,
        destination: Position,
    ) -> Result<(), GameError> {
        self.is_move_legal(Player::Peer, origin, destination)?;

        if let Some(piece) = self.game_ctx.pieces.remove(&origin) {
            self.game_ctx.pieces.insert(destination, piece);
        }

        self.game_ctx.player_in_turn = Player::Local;

        Ok(())
    }
}

#[derive(Debug, Display, Clone, Copy, PartialEq, Eq)]
pub enum Player {
    Local,
    Peer,
}

/// Context for handling commitments.
#[derive(Debug)]
#[expect(dead_code)]
pub struct CommitmentContext<CS: CommitmentScheme> {
    pp_own: CS::PublicParameters,
    pp_peer: CS::PublicParameters,
}

/// Current game state.
#[derive(Debug)]
pub struct GameContext<CS: CommitmentScheme> {
    player_in_turn: Player,
    pieces: HashMap<Position, Piece<CS>>,
}

#[derive(Debug, thiserror::Error)]
pub enum GameError {
    #[error("cannot move out of turn: player {0}")]
    NotInTurn(Player),
    #[error("cannot move enemy pieces: player {0}")]
    CannotMoveEnemyPiece(Player),
    #[error("no piece at origin")]
    NoPieceAtOrigin,
    #[error("cannot move into own piece: player {0}")]
    CannotMoveIntoOwnPiece(Player),
    #[error("piece not allowed to move")]
    CannotMoveUnmovablePiece,
    #[error("play error: {0}")]
    Play(#[from] PlayError),
}

#[cfg(test)]
mod tests {
    use std::{collections::VecDeque, sync::Arc, time::Duration};

    use tokio::{sync::Mutex, time::timeout};

    use crate::{
        model::{EnemyPiece, FriendlyPiece, Rank},
        testutils::{
            enemy_piece, friendly_piece, make_setup_output, TestCommitmentValue, TestTransport,
        },
        transport::Message,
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
     * - cannot move into water
     * - cannot move over water as scout
     * - cannot move more than one space as non-scout
     * - can move more than one space as scout
     * - cannot move as bomb or flag
     * - cannot move over pieces as scout
     * - cannot move into friendly space
     * - win when flag is captured
     */

    #[tokio::test]
    async fn moves_are_illegal_when_not_in_turn() {
        let mut game_state = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: Arc::new(Mutex::new(VecDeque::new())),
            }),
            make_setup_output(
                [
                    (Position(0, 0), friendly_piece(Rank::Major)),
                    (Position(0, 1), friendly_piece(Rank::Flag)),
                    (Position(9, 0), enemy_piece(Rank::Major)),
                    (Position(9, 1), enemy_piece(Rank::Flag)),
                ],
                false,
            ),
        );
        assert!(matches!(
            game_state.is_move_legal(Player::Local, Position(0, 0), Position(1, 0)),
            Err(GameError::NotInTurn(Player::Local))
        ));
        assert!(matches!(
            game_state.move_piece(Position(0, 0), Position(1, 0)).await,
            Err(GameError::NotInTurn(Player::Local))
        ));
    }

    #[tokio::test]
    async fn moves_can_be_legal_when_in_turn() {
        let mut game_state = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: Arc::new(Mutex::new(VecDeque::new())),
            }),
            make_setup_output(
                [
                    (Position(0, 0), friendly_piece(Rank::Major)),
                    (Position(0, 1), friendly_piece(Rank::Flag)),
                    (Position(9, 0), enemy_piece(Rank::Major)),
                    (Position(9, 1), enemy_piece(Rank::Flag)),
                ],
                true,
            ),
        );

        assert!(matches!(
            game_state.is_move_legal(Player::Local, Position(0, 0), Position(1, 0)),
            Ok(())
        ));

        assert!(matches!(
            game_state.move_piece(Position(0, 0), Position(1, 0)).await,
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
        assert_eq!(game_state.game_ctx.player_in_turn, Player::Peer);
    }

    #[tokio::test]
    async fn moving_nothing_is_illegal() {
        let mut game_state = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: Arc::new(Mutex::new(VecDeque::new())),
            }),
            make_setup_output(
                [
                    (Position(0, 0), friendly_piece(Rank::Major)),
                    (Position(0, 1), friendly_piece(Rank::Flag)),
                    (Position(9, 0), enemy_piece(Rank::Major)),
                    (Position(9, 1), enemy_piece(Rank::Flag)),
                ],
                true,
            ),
        );

        assert!(matches!(
            game_state.is_move_legal(Player::Local, Position(2, 0), Position(3, 0)),
            Err(GameError::NoPieceAtOrigin)
        ));

        assert!(matches!(
            game_state.move_piece(Position(2, 0), Position(3, 0)).await,
            Err(GameError::NoPieceAtOrigin)
        ));

        assert!(game_state.piece_at(Position(2, 0)).is_none());
        assert!(game_state.piece_at(Position(3, 0)).is_none());
        assert_eq!(game_state.game_ctx.player_in_turn, Player::Local);
    }

    #[tokio::test]
    async fn moving_enemy_pieces_is_illegal() {
        let mut game_state = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: Arc::new(Mutex::new(VecDeque::new())),
            }),
            make_setup_output(
                [
                    (Position(0, 0), friendly_piece(Rank::Major)),
                    (Position(0, 1), friendly_piece(Rank::Flag)),
                    (Position(9, 0), enemy_piece(Rank::Major)),
                    (Position(9, 1), enemy_piece(Rank::Flag)),
                ],
                true,
            ),
        );

        assert!(matches!(
            game_state.is_move_legal(Player::Local, Position(9, 0), Position(8, 0)),
            Err(GameError::CannotMoveEnemyPiece(Player::Local))
        ));

        assert!(matches!(
            game_state.move_piece(Position(9, 0), Position(8, 0)).await,
            Err(GameError::CannotMoveEnemyPiece(Player::Local))
        ));

        assert!(matches!(
            game_state.piece_at(Position(9, 0)),
            Some(Piece::Enemy(EnemyPiece { .. }))
        ));
        assert!(game_state.piece_at(Position(8, 0)).is_none());
        assert_eq!(game_state.game_ctx.player_in_turn, Player::Local);
    }

    #[tokio::test]
    async fn peer_can_have_move_when_in_turn() {
        let message_queue = Arc::new(Mutex::new(VecDeque::new()));
        let mut game_state = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: message_queue.clone(),
            }),
            make_setup_output(
                [
                    (Position(0, 0), friendly_piece(Rank::Major)),
                    (Position(0, 1), friendly_piece(Rank::Flag)),
                    (Position(9, 0), enemy_piece(Rank::Major)),
                    (Position(9, 1), enemy_piece(Rank::Flag)),
                ],
                false,
            ),
        );

        assert_eq!(game_state.game_ctx.player_in_turn, Player::Peer);

        timeout(Duration::from_secs(5), async {
            {
                let mut queue = message_queue.lock().await;
                queue.push_back(Message::Move(Position(9, 0), Position(8, 0)));
                queue.push_back(Message::Opening(TestCommitmentValue::from(true), ()));
            }

            let peer_move_result = game_state.wait_for_peer_move().await;
            assert!(
                matches!(peer_move_result, Ok(())),
                "expected successful peer move but got: {:?}",
                peer_move_result
            );

            assert!(game_state.piece_at(Position(9, 0)).is_none());
            assert!(matches!(
                game_state.piece_at(Position(8, 0)),
                Some(Piece::Enemy(EnemyPiece { .. }))
            ));
            assert_eq!(game_state.game_ctx.player_in_turn, Player::Local);
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn peer_cannot_have_move_when_not_in_turn() {
        let mut game_state = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: Arc::new(Mutex::new(VecDeque::new())),
            }),
            make_setup_output(
                [
                    (Position(0, 0), friendly_piece(Rank::Major)),
                    (Position(0, 1), friendly_piece(Rank::Flag)),
                    (Position(9, 0), enemy_piece(Rank::Major)),
                    (Position(9, 1), enemy_piece(Rank::Flag)),
                ],
                true,
            ),
        );

        assert!(matches!(
            game_state.wait_for_peer_move().await,
            Err(GameError::NotInTurn(Player::Peer))
        ));
    }

    #[tokio::test]
    async fn peer_rank_visible_after_battle() {
        let message_queue = Arc::new(Mutex::new(VecDeque::new()));
        let mut game = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: message_queue.clone(),
            }),
            make_setup_output(
                [
                    (Position(0, 0), friendly_piece(Rank::Major)),
                    (Position(0, 1), friendly_piece(Rank::Flag)),
                    (Position(0, 2), friendly_piece(Rank::Scout)),
                    (Position(9, 0), enemy_piece(Rank::Major)),
                    (Position(9, 1), enemy_piece(Rank::Flag)),
                    (Position(9, 2), enemy_piece(Rank::Marshall)),
                ],
                true,
            ),
        );

        assert!(matches!(
            game.piece_at(Position(9, 2)),
            Some(Piece::Enemy(EnemyPiece { rank: None, .. }))
        ));

        message_queue.lock().await.push_back(Message::Opening(
            TestCommitmentValue::from(Rank::Marshall as u32),
            (),
        ));

        timeout(
            Duration::from_secs(10),
            game.move_piece(Position(0, 2), Position(9, 2)),
        )
        .await
        .unwrap()
        .unwrap();

        assert!(matches!(
            game.piece_at(Position(9, 2)),
            Some(Piece::Enemy(EnemyPiece {
                rank: Some(Rank::Marshall),
                ..
            }))
        ));
    }
}

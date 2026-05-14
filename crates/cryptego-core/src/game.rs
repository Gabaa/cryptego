//! Game state and logic.

use tracing::{debug, info};

use crate::{
    commit::{AdditiveCommitmentScheme, CommitmentScheme},
    model::{
        BattleOutcome, CommitmentContext, GameContext, Move, MoveLegalityCondition,
        MoveLegalityError, Piece, Player, Position,
    },
    protocol::{Protocol, play::PlayError},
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
}

impl<CS: AdditiveCommitmentScheme, T: Transport<CS>> GameEngine<CS, T> {
    pub fn new(protocol: Protocol<CS, T>, commit_ctx: CommitmentContext<CS>) -> Self {
        GameEngine {
            protocol,
            commit_ctx,
        }
    }

    /// Perform the given move.
    pub async fn move_piece(
        &mut self,
        ctx: &mut GameContext<CS>,
        mv: Move,
    ) -> Result<(), GameError> {
        info!("Moving a piece for {}", mv.acting_player);
        handle_move(ctx, &mut self.protocol, &self.commit_ctx, mv).await
    }

    /// Receive a move from the peer.
    pub async fn wait_for_peer_move(&mut self, ctx: &GameContext<CS>) -> Result<Move, GameError> {
        info!("Waiting for peer to send a move.");
        if ctx.player_in_turn != Player::Peer {
            return Err(GameError::NotInTurn(Player::Peer));
        }

        Ok(self.protocol.receive_move().await?)
    }
}

async fn handle_move<CS: CommitmentScheme, T: Transport<CS>>(
    game_ctx: &mut GameContext<CS>,
    protocol: &mut Protocol<CS, T>,
    commit_ctx: &CommitmentContext<CS>,
    mv: Move,
) -> Result<(), GameError> {
    debug!("Checking move legality.");
    let conditions = mv.is_legal(game_ctx)?;

    if let Player::Local = mv.acting_player {
        debug!("Sending move to peer.");
        protocol.perform_move(mv.origin, mv.destination).await?;
    }

    for cond in conditions {
        match cond {
            MoveLegalityCondition::CheckCanMove => match mv.acting_player {
                Player::Local => {
                    protocol
                        .prove_friendly_piece_can_move(game_ctx, mv.origin)
                        .await?
                }
                Player::Peer => {
                    protocol
                        .verify_enemy_piece_can_move(game_ctx, commit_ctx, mv.origin)
                        .await?
                }
            },
            MoveLegalityCondition::CheckIsScout => match mv.acting_player {
                Player::Local => {
                    protocol
                        .prove_friendly_piece_is_scout(game_ctx, mv.origin)
                        .await?
                }
                Player::Peer => {
                    protocol
                        .verify_enemy_piece_is_scout(game_ctx, commit_ctx, mv.origin)
                        .await?
                }
            },
        }
    }

    if let Some(_piece) = game_ctx.pieces.get(&mv.destination) {
        // There is a piece at the destination. Battle!
        handle_battle(game_ctx, protocol, commit_ctx, mv).await?;
    } else {
        // Just move the piece.
        let piece = game_ctx.pieces.remove(&mv.origin).unwrap();
        game_ctx.pieces.insert(mv.destination, piece);
    }

    game_ctx.player_in_turn = mv.acting_player.other_player();

    Ok(())
}

async fn handle_battle<CS: CommitmentScheme, T: Transport<CS>>(
    game_ctx: &mut GameContext<CS>,
    protocol: &mut Protocol<CS, T>,
    commit_ctx: &CommitmentContext<CS>,
    mv: Move,
) -> Result<(), GameError> {
    // TODO: move this if up
    if let Some(piece) = game_ctx.pieces.get(&mv.destination) {
        // The attacking piece must belong to the acting player.
        if piece.belongs_to(mv.acting_player) {
            return Err(GameError::CannotMoveIntoOwnPiece(mv.acting_player));
        }

        // The attacking player reveals the rank of the moved piece.
        let origin_rank = if let Some(piece) = game_ctx.pieces.get_mut(&mv.origin) {
            if !piece.belongs_to(mv.acting_player) {
                return Err(GameError::CannotMoveEnemyPiece(mv.acting_player));
            }

            match piece {
                Piece::Friendly(friendly_piece) => {
                    if !friendly_piece.rank_com.is_revealed() {
                        protocol.open_rank(friendly_piece).await?;
                        friendly_piece.rank_com.reveal();
                    }

                    friendly_piece.rank
                }
                Piece::Enemy(enemy_piece) => match enemy_piece.rank {
                    Some(rank) => rank,
                    None => {
                        let rank = protocol
                            .recv_rank_opening(commit_ctx.pp_peer(), enemy_piece)
                            .await?;
                        enemy_piece.rank = Some(rank);
                        rank
                    }
                },
            }
        } else {
            unreachable!()
        };

        // The defending player reveals the rank of the destination piece.
        let destination_rank = if let Some(piece) = game_ctx.pieces.get_mut(&mv.destination) {
            if piece.belongs_to(mv.acting_player) {
                return Err(GameError::CannotMoveIntoOwnPiece(mv.acting_player));
            }

            match piece {
                Piece::Friendly(friendly_piece) => {
                    if !friendly_piece.rank_com.is_revealed() {
                        protocol.open_rank(friendly_piece).await?;
                        friendly_piece.rank_com.reveal();
                    }

                    friendly_piece.rank
                }
                Piece::Enemy(enemy_piece) => match enemy_piece.rank {
                    Some(rank) => rank,
                    None => {
                        let rank = protocol
                            .recv_rank_opening(commit_ctx.pp_peer(), enemy_piece)
                            .await?;
                        enemy_piece.rank = Some(rank);
                        rank
                    }
                },
            }
        } else {
            unreachable!();
        };

        let outcome = origin_rank
            .wins_battle_against(destination_rank)
            .ok_or(PlayError::ImmobilePieceMoved)?;

        match outcome {
            BattleOutcome::Win => {
                // Remove the attacked piece.
                let piece = game_ctx.pieces.remove(&mv.origin).unwrap();
                game_ctx.pieces.insert(mv.destination, piece);
            }
            BattleOutcome::Draw => {
                // Remove both pieces.
                game_ctx.pieces.remove(&mv.origin);
                game_ctx.pieces.remove(&mv.destination);
            }
            BattleOutcome::Lose => {
                // Remove the attacking piece.
                game_ctx.pieces.remove(&mv.origin);
            }
        }
    }

    Ok(())
}

#[derive(Debug, thiserror::Error)]
pub enum GameError {
    #[error("Illegal move: {0}")]
    IllegalMove(#[from] MoveLegalityError),
    #[error("cannot move out of turn: player {0}")]
    NotInTurn(Player),
    #[error("cannot move enemy pieces: player {0}")]
    CannotMoveEnemyPiece(Player),
    #[error("no piece at origin")]
    NoPieceAtOrigin,
    #[error("cannot move into own piece: player {0}")]
    CannotMoveIntoOwnPiece(Player),
    #[error("piece not allowed to move: player {0}")]
    CannotMoveUnmovablePiece(Player),
    #[error("play error: {0}")]
    Play(#[from] PlayError),
    #[error("Attempted to move a non-scout piece multiple spaces: player {0}")]
    CannotMoveNonScoutMultipleSpaces(Player),
}

#[cfg(test)]
mod tests {
    use std::{collections::VecDeque, sync::Arc, time::Duration};

    use tokio::{sync::Mutex, time::timeout};

    use crate::{
        model::{EnemyPiece, FriendlyPiece, Rank},
        testutils::{
            TestCommitmentValue, TestTransport, enemy_piece, friendly_piece, make_setup_output,
        },
        transport::Message,
    };

    use super::*;

    /* TODO test list
     * - cannot move more than one space as non-scout
     * - can move more than one space as scout
     * - cannot move as bomb or flag
     * - cannot move over pieces as scout
     * - cannot move into friendly space
     * - win when flag is captured
     * - cannot move when game is won
     */

    #[tokio::test]
    async fn moves_are_illegal_when_not_in_turn() {
        let setup_output = make_setup_output(
            [
                (Position(0, 0), friendly_piece(Rank::Major)),
                (Position(0, 1), friendly_piece(Rank::Flag)),
                (Position(9, 0), enemy_piece(Rank::Major)),
                (Position(9, 1), enemy_piece(Rank::Flag)),
            ],
            false,
        );
        let (mut game_ctx, commit_ctx) = setup_output.to_contexts();
        let mut game_state = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: Arc::new(Mutex::new(VecDeque::new())),
            }),
            commit_ctx,
        );
        let mv = Move::new(Position(0, 0), Position(1, 0), Player::Local);
        assert!(matches!(
            game_state.move_piece(&mut game_ctx, mv).await,
            Err(GameError::IllegalMove(MoveLegalityError::NotInTurn(
                Player::Local
            )))
        ));
    }

    #[tokio::test]
    async fn moves_can_be_legal_when_in_turn() {
        let setup_output = make_setup_output(
            [
                (Position(0, 0), friendly_piece(Rank::Major)),
                (Position(0, 1), friendly_piece(Rank::Flag)),
                (Position(9, 0), enemy_piece(Rank::Major)),
                (Position(9, 1), enemy_piece(Rank::Flag)),
            ],
            true,
        );
        let (mut game_ctx, commit_ctx) = setup_output.to_contexts();
        let mut game_state = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: Arc::new(Mutex::new(VecDeque::new())),
            }),
            commit_ctx,
        );

        assert!(matches!(
            game_state
                .move_piece(
                    &mut game_ctx,
                    Move::new(Position(0, 0), Position(1, 0), Player::Local)
                )
                .await,
            Ok(())
        ));

        assert!(game_ctx.piece_at(Position(0, 0)).is_none());
        assert!(matches!(
            game_ctx.piece_at(Position(1, 0)),
            Some(Piece::Friendly(FriendlyPiece {
                rank: Rank::Major,
                ..
            }))
        ));
        assert_eq!(game_ctx.player_in_turn, Player::Peer);
    }

    #[tokio::test]
    async fn moving_nothing_is_illegal() {
        let setup_output = make_setup_output(
            [
                (Position(0, 0), friendly_piece(Rank::Major)),
                (Position(0, 1), friendly_piece(Rank::Flag)),
                (Position(9, 0), enemy_piece(Rank::Major)),
                (Position(9, 1), enemy_piece(Rank::Flag)),
            ],
            true,
        );
        let (mut game_ctx, commit_ctx) = setup_output.to_contexts();
        let mut game_state = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: Arc::new(Mutex::new(VecDeque::new())),
            }),
            commit_ctx,
        );

        assert!(matches!(
            game_state
                .move_piece(
                    &mut game_ctx,
                    Move::new(Position(2, 0), Position(3, 0), Player::Local)
                )
                .await,
            Err(GameError::IllegalMove(MoveLegalityError::NoPieceAtOrigin))
        ));

        assert!(game_ctx.piece_at(Position(2, 0)).is_none());
        assert!(game_ctx.piece_at(Position(3, 0)).is_none());
        assert_eq!(game_ctx.player_in_turn, Player::Local);
    }

    #[tokio::test]
    async fn moving_enemy_pieces_is_illegal() {
        let setup_output = make_setup_output(
            [
                (Position(0, 0), friendly_piece(Rank::Major)),
                (Position(0, 1), friendly_piece(Rank::Flag)),
                (Position(9, 0), enemy_piece(Rank::Major)),
                (Position(9, 1), enemy_piece(Rank::Flag)),
            ],
            true,
        );
        let (mut game_ctx, commit_ctx) = setup_output.to_contexts();
        let mut game_state = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: Arc::new(Mutex::new(VecDeque::new())),
            }),
            commit_ctx,
        );

        assert!(matches!(
            game_state
                .move_piece(
                    &mut game_ctx,
                    Move::new(Position(9, 0), Position(8, 0), Player::Local)
                )
                .await,
            Err(GameError::IllegalMove(
                MoveLegalityError::CannotMoveEnemyPiece(Player::Local)
            ))
        ));

        assert!(matches!(
            game_ctx.piece_at(Position(9, 0)),
            Some(Piece::Enemy(EnemyPiece { .. }))
        ));
        assert!(game_ctx.piece_at(Position(8, 0)).is_none());
        assert_eq!(game_ctx.player_in_turn, Player::Local);
    }

    #[tokio::test]
    async fn peer_can_have_move_when_in_turn() {
        let setup_output = make_setup_output(
            [
                (Position(0, 0), friendly_piece(Rank::Major)),
                (Position(0, 1), friendly_piece(Rank::Flag)),
                (Position(9, 0), enemy_piece(Rank::Major)),
                (Position(9, 1), enemy_piece(Rank::Flag)),
            ],
            false,
        );
        let (mut game_ctx, commit_ctx) = setup_output.to_contexts();
        let message_queue = Arc::new(Mutex::new(VecDeque::new()));
        let mut game = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: message_queue.clone(),
            }),
            commit_ctx,
        );

        assert_eq!(game_ctx.player_in_turn, Player::Peer);

        timeout(Duration::from_secs(5), async {
            {
                let mut queue = message_queue.lock().await;
                queue.push_back(Message::Move(Position(9, 0), Position(8, 0)));
                queue.push_back(Message::Opening(TestCommitmentValue::from(true), ()));
            }

            let mv = game.wait_for_peer_move(&game_ctx).await.unwrap();
            game.move_piece(&mut game_ctx, mv).await.unwrap();

            assert!(game_ctx.piece_at(Position(9, 0)).is_none());
            assert!(matches!(
                game_ctx.piece_at(Position(8, 0)),
                Some(Piece::Enemy(EnemyPiece { .. }))
            ));
            assert_eq!(game_ctx.player_in_turn, Player::Local);
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn peer_cannot_have_move_when_not_in_turn() {
        let setup_output = make_setup_output(
            [
                (Position(0, 0), friendly_piece(Rank::Major)),
                (Position(0, 1), friendly_piece(Rank::Flag)),
                (Position(9, 0), enemy_piece(Rank::Major)),
                (Position(9, 1), enemy_piece(Rank::Flag)),
            ],
            true,
        );
        let (game_ctx, commit_ctx) = setup_output.to_contexts();
        let mut game_state = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: Arc::new(Mutex::new(VecDeque::new())),
            }),
            commit_ctx,
        );

        assert!(matches!(
            game_state.wait_for_peer_move(&game_ctx).await,
            Err(GameError::NotInTurn(Player::Peer))
        ));
    }

    #[tokio::test]
    async fn peer_rank_visible_after_battle() {
        let setup_output = make_setup_output(
            [
                (Position(0, 0), friendly_piece(Rank::Scout)),
                (Position(0, 1), friendly_piece(Rank::Flag)),
                (Position(0, 2), friendly_piece(Rank::Major)),
                (Position(9, 0), enemy_piece(Rank::Marshall)),
                (Position(9, 1), enemy_piece(Rank::Flag)),
                (Position(9, 2), enemy_piece(Rank::Major)),
            ],
            true,
        );
        let (mut game_ctx, commit_ctx) = setup_output.to_contexts();
        let message_queue = Arc::new(Mutex::new(VecDeque::new()));
        let mut game = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: message_queue.clone(),
            }),
            commit_ctx,
        );

        assert!(matches!(
            game_ctx.piece_at(Position(9, 0)),
            Some(Piece::Enemy(EnemyPiece { rank: None, .. }))
        ));

        message_queue.lock().await.push_back(Message::Opening(
            TestCommitmentValue::from(Rank::Marshall as u32),
            (),
        ));

        timeout(
            Duration::from_secs(10),
            game.move_piece(
                &mut game_ctx,
                Move::new(Position(0, 0), Position(9, 0), Player::Local),
            ),
        )
        .await
        .unwrap()
        .unwrap();

        assert!(matches!(
            game_ctx.piece_at(Position(9, 0)),
            Some(Piece::Enemy(EnemyPiece {
                rank: Some(Rank::Marshall),
                ..
            }))
        ));
    }

    #[tokio::test]
    async fn peer_rank_visible_after_peer_initiated_battle() {
        let setup_output = make_setup_output(
            [
                (Position(0, 0), friendly_piece(Rank::Spy)),
                (Position(0, 1), friendly_piece(Rank::Flag)),
                (Position(0, 2), friendly_piece(Rank::Major)),
                (Position(9, 0), enemy_piece(Rank::Scout)),
                (Position(9, 1), enemy_piece(Rank::Flag)),
            ],
            false,
        );
        let (mut game_ctx, commit_ctx) = setup_output.to_contexts();
        let message_queue = Arc::new(Mutex::new(VecDeque::new()));
        let mut game = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: message_queue.clone(),
            }),
            commit_ctx,
        );

        assert!(matches!(
            game_ctx.piece_at(Position(9, 0)),
            Some(Piece::Enemy(EnemyPiece { rank: None, .. }))
        ));

        {
            let mut queue = message_queue.lock().await;
            queue.push_back(Message::Move(Position(9, 0), Position(0, 0)));
            queue.push_back(Message::Opening(TestCommitmentValue(true as u32), ()));
            queue.push_back(Message::Opening(
                TestCommitmentValue(Rank::Scout as u32),
                (),
            ));
        }

        let mv = timeout(Duration::from_secs(10), game.wait_for_peer_move(&game_ctx))
            .await
            .unwrap()
            .unwrap();
        game.move_piece(&mut game_ctx, mv).await.unwrap();

        let piece = game_ctx.piece_at(Position(0, 0));
        assert!(
            matches!(
                piece,
                Some(Piece::Enemy(EnemyPiece {
                    rank: Some(Rank::Scout),
                    can_move: Some(true),
                    ..
                }))
            ),
            "expected scout piece that can move, got {piece:?}"
        );
    }

    #[tokio::test]
    async fn peer_movability_visible_after_move() {
        let setup_output = make_setup_output(
            [
                (Position(0, 0), friendly_piece(Rank::Major)),
                (Position(0, 1), friendly_piece(Rank::Flag)),
                (Position(0, 2), friendly_piece(Rank::Scout)),
                (Position(9, 0), enemy_piece(Rank::Major)),
                (Position(9, 1), enemy_piece(Rank::Flag)),
                (Position(9, 2), enemy_piece(Rank::Marshall)),
            ],
            false,
        );
        let (mut game_ctx, commit_ctx) = setup_output.to_contexts();
        let message_queue = Arc::new(Mutex::new(VecDeque::new()));
        let mut game = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: message_queue.clone(),
            }),
            commit_ctx,
        );

        assert!(matches!(
            game_ctx.piece_at(Position(9, 2)),
            Some(Piece::Enemy(EnemyPiece { can_move: None, .. }))
        ));

        {
            let mut queue = message_queue.lock().await;
            queue.push_back(Message::Move(Position(9, 2), Position(8, 2)));
            queue.push_back(Message::Opening(TestCommitmentValue::from(true), ()));
        }

        let mv = timeout(Duration::from_secs(10), game.wait_for_peer_move(&game_ctx))
            .await
            .unwrap()
            .unwrap();
        game.move_piece(&mut game_ctx, mv).await.unwrap();

        assert!(matches!(
            game_ctx.piece_at(Position(8, 2)),
            Some(Piece::Enemy(EnemyPiece {
                can_move: Some(true),
                ..
            }))
        ));
    }

    #[tokio::test]
    async fn cannot_move_into_lake() {
        let setup_output = make_setup_output(
            [
                (Position(0, 0), friendly_piece(Rank::Major)),
                (Position(0, 1), friendly_piece(Rank::Flag)),
                (Position(0, 2), friendly_piece(Rank::Scout)),
                (Position(9, 0), enemy_piece(Rank::Major)),
                (Position(9, 1), enemy_piece(Rank::Flag)),
                (Position(9, 2), enemy_piece(Rank::Marshall)),
            ],
            true,
        );
        let (mut game_ctx, commit_ctx) = setup_output.to_contexts();
        let message_queue = Arc::new(Mutex::new(VecDeque::new()));
        let mut game = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: message_queue.clone(),
            }),
            commit_ctx,
        );

        assert!(matches!(
            game_ctx.piece_at(Position(0, 2)),
            Some(Piece::Friendly(FriendlyPiece {
                rank: Rank::Scout,
                ..
            }))
        ));

        let error = game
            .move_piece(
                &mut game_ctx,
                Move::new(Position(0, 2), Position(4, 2), Player::Local),
            )
            .await
            .unwrap_err();
        assert!(matches!(
            error,
            GameError::IllegalMove(MoveLegalityError::CannotMoveIntoLake)
        ));

        assert!(matches!(
            game_ctx.piece_at(Position(0, 2)),
            Some(Piece::Friendly(FriendlyPiece {
                rank: Rank::Scout,
                ..
            }))
        ));

        // Try to move completely over lake.
        let error = game
            .move_piece(
                &mut game_ctx,
                Move::new(Position(0, 2), Position(6, 2), Player::Local),
            )
            .await
            .unwrap_err();
        assert!(matches!(
            error,
            GameError::IllegalMove(MoveLegalityError::CannotMoveIntoLake)
        ));

        assert!(matches!(
            game_ctx.piece_at(Position(0, 2)),
            Some(Piece::Friendly(FriendlyPiece {
                rank: Rank::Scout,
                ..
            }))
        ));
    }
}

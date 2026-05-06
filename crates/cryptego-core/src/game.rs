//! Game state and logic.

use crate::{
    commit::{AdditiveCommitmentScheme, CommitmentScheme},
    model::{
        BattleOutcome, EnemyPiece, GameContext, Move, MoveLegalityCondition, MoveLegalityError,
        Piece, Player, Position, Rank,
    },
    protocol::{play::PlayError, setup::SetupOutput, Protocol},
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
            game_ctx: GameContext::new(setup_output.piece_map, player_in_turn),
        }
    }

    pub fn piece_at(&self, position: Position) -> Option<&Piece<CS>> {
        self.game_ctx.pieces.get(&position)
    }

    pub async fn move_piece(
        &mut self,
        origin: Position,
        destination: Position,
    ) -> Result<(), GameError> {
        let mv = Move::new(origin, destination, Player::Local);
        self.protocol.perform_move(origin, destination).await?;
        handle_local_move(&mut self.game_ctx, &mut self.protocol, &self.commit_ctx, mv).await
    }

    /// Check if the peer has made a move.
    ///
    /// Returns `Ok(())` if the peer has made a move and it has been successfully processed in this
    /// call, and returns `Err(..)` otherwise.
    pub async fn wait_for_peer_move(&mut self) -> Result<(), GameError> {
        if self.game_ctx.player_in_turn != Player::Peer {
            return Err(GameError::NotInTurn(Player::Peer));
        }

        let mv = self.protocol.receive_move().await?;
        handle_peer_move(&mut self.game_ctx, &mut self.protocol, &self.commit_ctx, mv).await
    }
}

async fn handle_local_move<CS: CommitmentScheme, T: Transport<CS>>(
    game_ctx: &mut GameContext<CS>,
    protocol: &mut Protocol<CS, T>,
    commit_ctx: &CommitmentContext<CS>,
    mv: Move,
) -> Result<(), GameError> {
    let conditions = mv.is_legal(game_ctx)?;

    for cond in conditions {
        match cond {
            MoveLegalityCondition::CheckCanMove => {
                prove_friendly_piece_can_move(game_ctx, protocol, mv.origin).await?;
            }
            MoveLegalityCondition::CheckIsScout => {
                prove_friendly_piece_is_scout(game_ctx, protocol, mv.origin).await?;
            }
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

    game_ctx.player_in_turn = Player::Peer;

    Ok(())
}

async fn handle_peer_move<CS: CommitmentScheme, T: Transport<CS>>(
    game_ctx: &mut GameContext<CS>,
    protocol: &mut Protocol<CS, T>,
    commit_ctx: &CommitmentContext<CS>,
    mv: Move,
) -> Result<(), GameError> {
    let conditions = mv.is_legal(game_ctx)?;

    for cond in conditions {
        match cond {
            MoveLegalityCondition::CheckCanMove => {
                verify_enemy_piece_can_move(game_ctx, protocol, commit_ctx, mv.origin).await?;
            }
            MoveLegalityCondition::CheckIsScout => {
                verify_enemy_piece_is_scout(game_ctx, protocol, commit_ctx, mv.origin).await?;
            }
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

    game_ctx.player_in_turn = Player::Local;

    Ok(())
}

async fn prove_friendly_piece_can_move<CS: CommitmentScheme, T: Transport<CS>>(
    game_ctx: &mut GameContext<CS>,
    protocol: &mut Protocol<CS, T>,
    origin: Position,
) -> Result<(), GameError> {
    let friendly_piece = match game_ctx.pieces.get_mut(&origin) {
        Some(Piece::Friendly(piece)) => Ok(piece),
        Some(Piece::Enemy(_)) => Err(GameError::CannotMoveEnemyPiece(Player::Local)),
        None => Err(GameError::NoPieceAtOrigin),
    }?;

    protocol.open_move(friendly_piece).await?;
    friendly_piece.move_com.reveal();

    Ok(())
}

async fn verify_enemy_piece_can_move<CS: CommitmentScheme, T: Transport<CS>>(
    game_ctx: &mut GameContext<CS>,
    protocol: &mut Protocol<CS, T>,
    commit_ctx: &CommitmentContext<CS>,
    origin: Position,
) -> Result<(), GameError> {
    let enemy_piece = match game_ctx.pieces.get_mut(&origin) {
        Some(Piece::Enemy(piece)) => Ok(piece),
        Some(Piece::Friendly(_)) => Err(GameError::CannotMoveEnemyPiece(Player::Peer)),
        None => Err(GameError::NoPieceAtOrigin),
    }?;

    let can_move = protocol
        .recv_move_opening(&commit_ctx.pp_peer, enemy_piece)
        .await?;

    enemy_piece.can_move = Some(can_move);

    if !can_move {
        return Err(GameError::CannotMoveUnmovablePiece(Player::Peer));
    }

    Ok(())
}

async fn recv_enemy_piece_rank<CS: CommitmentScheme, T: Transport<CS>>(
    game_ctx: &mut GameContext<CS>,
    protocol: &mut Protocol<CS, T>,
    commit_ctx: &CommitmentContext<CS>,
    origin: Position,
) -> Result<Rank, GameError> {
    let enemy_piece = match game_ctx.pieces.get_mut(&origin) {
        Some(Piece::Enemy(piece)) => Ok(piece),
        Some(Piece::Friendly(_)) => Err(GameError::CannotMoveEnemyPiece(Player::Peer)),
        None => Err(GameError::NoPieceAtOrigin),
    }?;

    let rank = protocol
        .recv_rank_opening(&commit_ctx.pp_peer, enemy_piece)
        .await?;

    enemy_piece.rank = Some(rank);

    if rank != Rank::Scout {
        return Err(GameError::CannotMoveNonScoutMultipleSpaces(Player::Peer));
    }

    Ok(rank)
}

async fn prove_friendly_piece_is_scout<CS: CommitmentScheme, T: Transport<CS>>(
    game_ctx: &mut GameContext<CS>,
    protocol: &mut Protocol<CS, T>,
    origin: Position,
) -> Result<(), GameError> {
    let friendly_piece = match game_ctx.pieces.get_mut(&origin) {
        Some(Piece::Friendly(piece)) => Ok(piece),
        Some(Piece::Enemy(_)) => Err(GameError::CannotMoveEnemyPiece(Player::Local)),
        None => Err(GameError::NoPieceAtOrigin),
    }?;

    protocol.open_rank(friendly_piece).await?;
    friendly_piece.rank_com.reveal();

    Ok(())
}

async fn verify_enemy_piece_is_scout<CS: CommitmentScheme, T: Transport<CS>>(
    game_ctx: &mut GameContext<CS>,
    protocol: &mut Protocol<CS, T>,
    commit_ctx: &CommitmentContext<CS>,
    origin: Position,
) -> Result<(), GameError> {
    let enemy_piece = match game_ctx.pieces.get_mut(&origin) {
        Some(Piece::Enemy(piece)) => Ok(piece),
        Some(Piece::Friendly(_)) => Err(GameError::CannotMoveEnemyPiece(Player::Peer)),
        None => Err(GameError::NoPieceAtOrigin),
    }?;

    let rank = protocol
        .recv_rank_opening(&commit_ctx.pp_peer, enemy_piece)
        .await?;

    enemy_piece.rank = Some(rank);

    if rank != Rank::Scout {
        return Err(GameError::CannotMoveNonScoutMultipleSpaces(Player::Peer));
    }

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
        // TODO: let chain, requires 2024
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
                            .recv_rank_opening(&commit_ctx.pp_peer, enemy_piece)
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
                            .recv_rank_opening(&commit_ctx.pp_peer, enemy_piece)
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

async fn do_peer_move<CS: CommitmentScheme>(
    game_ctx: &mut GameContext<CS>,
    origin: Position,
    destination: Position,
) -> Result<(), GameError> {
    let enemy_piece = match game_ctx.pieces.get(&origin) {
        Some(Piece::Enemy(piece)) => Ok(piece),
        Some(Piece::Friendly(_)) => Err(GameError::CannotMoveEnemyPiece(Player::Peer)),
        None => Err(GameError::NoPieceAtOrigin),
    }?;

    match game_ctx.pieces.get(&destination) {
        Some(destination_piece) => match destination_piece {
            Piece::Friendly(friendly_piece) => {
                let friendly_rank = friendly_piece.rank;

                let Some(enemy_rank) = enemy_piece.rank else {
                    panic!("enemy rank should have been opened: {:?}", enemy_piece);
                };

                match enemy_rank.wins_battle_against(friendly_rank) {
                    Some(BattleOutcome::Win) => {
                        // Remove friendly piece.
                        let piece = game_ctx.pieces.remove(&origin).unwrap();
                        game_ctx.pieces.insert(destination, piece);
                        Ok(())
                    }
                    Some(BattleOutcome::Draw) => {
                        // Remove both pieces.
                        game_ctx.pieces.remove(&origin);
                        game_ctx.pieces.remove(&destination);
                        Ok(())
                    }
                    Some(BattleOutcome::Lose) => {
                        // Remove enemy piece.
                        game_ctx.pieces.remove(&origin);
                        Ok(())
                    }
                    None => todo!("cannot attack"),
                }
            }
            Piece::Enemy(_) => Err(GameError::CannotMoveIntoOwnPiece(Player::Peer)),
        },
        None => {
            if let Some(piece) = game_ctx.pieces.remove(&origin) {
                game_ctx.pieces.insert(destination, piece);
            }

            game_ctx.player_in_turn = Player::Local;
            Ok(())
        }
    }
}

/// Context for handling commitments.
#[derive(Debug)]
#[expect(dead_code)]
pub struct CommitmentContext<CS: CommitmentScheme> {
    pp_own: CS::PublicParameters,
    pp_peer: CS::PublicParameters,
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
     * - cannot move when game is won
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
            game_state.move_piece(Position(0, 0), Position(1, 0)).await,
            Err(GameError::IllegalMove(MoveLegalityError::NotInTurn(
                Player::Local
            )))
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
            game_state.move_piece(Position(2, 0), Position(3, 0)).await,
            Err(GameError::IllegalMove(MoveLegalityError::NoPieceAtOrigin))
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
            game_state.move_piece(Position(9, 0), Position(8, 0)).await,
            Err(GameError::IllegalMove(
                MoveLegalityError::CannotMoveEnemyPiece(Player::Local)
            ))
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

    #[tokio::test]
    async fn peer_rank_visible_after_peer_initiated_battle() {
        let message_queue = Arc::new(Mutex::new(VecDeque::new()));
        let mut game = GameEngine::new(
            Protocol::new(TestTransport {
                message_queue: message_queue.clone(),
            }),
            make_setup_output(
                [
                    (Position(0, 0), friendly_piece(Rank::Spy)),
                    (Position(0, 1), friendly_piece(Rank::Flag)),
                    (Position(0, 2), friendly_piece(Rank::Major)),
                    (Position(9, 0), enemy_piece(Rank::Scout)),
                    (Position(9, 1), enemy_piece(Rank::Flag)),
                ],
                false,
            ),
        );

        assert!(matches!(
            game.piece_at(Position(9, 0)),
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

        timeout(Duration::from_secs(10), game.wait_for_peer_move())
            .await
            .unwrap()
            .unwrap();

        let piece = game.piece_at(Position(0, 0));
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
                false,
            ),
        );

        assert!(matches!(
            game.piece_at(Position(9, 2)),
            Some(Piece::Enemy(EnemyPiece { can_move: None, .. }))
        ));

        {
            let mut queue = message_queue.lock().await;
            queue.push_back(Message::Move(Position(9, 2), Position(8, 2)));
            queue.push_back(Message::Opening(TestCommitmentValue::from(true), ()));
        }

        timeout(Duration::from_secs(10), game.wait_for_peer_move())
            .await
            .unwrap()
            .unwrap();

        assert!(matches!(
            game.piece_at(Position(8, 2)),
            Some(Piece::Enemy(EnemyPiece {
                can_move: Some(true),
                ..
            }))
        ));
    }
}

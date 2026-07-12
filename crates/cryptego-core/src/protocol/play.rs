use strum::IntoEnumIterator;
use tracing::info_span;

use crate::{
    commit::CommitmentScheme,
    game::GameError,
    model::{
        BattleOutcome, CommitmentContext, EnemyPiece, FriendlyPiece, GameContext, Move, Piece,
        Player, Position, Rank,
    },
    protocol::Protocol,
    transport::{Message, Transport, TransportRecvError, TransportSendError},
};

impl<CS: CommitmentScheme, T: Transport<CS>> Protocol<CS, T> {
    pub async fn perform_move(
        &mut self,
        origin: Position,
        destination: Position,
    ) -> Result<(), PlayError> {
        info_span!("Sending move");
        self.transport
            .send(Message::Move(origin, destination))
            .await?;

        Ok(())
    }

    pub async fn concede(&mut self) -> Result<(), PlayError> {
        info_span!("Conceding");
        self.transport.send(Message::Concede).await?;
        Ok(())
    }

    pub async fn receive_move(&mut self) -> Result<Move, PlayError> {
        info_span!("Receiving move");
        let (origin, destination) = match self.transport.recv().await {
            Ok(Message::Move(origin, destination)) => (origin, destination),
            Ok(Message::Concede) => todo!(),
            Ok(_) => {
                return Err(PlayError::WrongMessageReceived(
                    "Expected peer to send Move or Concede",
                ));
            }
            Err(err) => return Err(err)?,
        };

        Ok(Move::new(origin, destination, Player::Peer))
    }

    pub async fn open_move(&mut self, piece: &FriendlyPiece<CS>) -> Result<(), PlayError> {
        self.transport
            .send(Message::Opening(
                piece.move_com.value().clone(),
                piece.move_com.randomness().clone(),
            ))
            .await?;
        Ok(())
    }

    pub async fn recv_move_opening(
        &mut self,
        pp_peer: &CS::PublicParameters,
        piece: &EnemyPiece<CS>,
    ) -> Result<bool, PlayError> {
        let Message::Opening(v, r) = self.transport.recv().await? else {
            return Err(PlayError::WrongMessageReceived("expected opening"));
        };

        if !CS::open(pp_peer, &v, &r, &piece.move_com) {
            return Err(PlayError::InvalidCommitmentOpening);
        }

        v.try_into()
            .map_err(|_| PlayError::InvalidMoveCommitmentValue)
    }

    pub async fn open_rank(&mut self, piece: &FriendlyPiece<CS>) -> Result<(), PlayError> {
        self.transport
            .send(Message::Opening(
                piece.rank_com.value().clone(),
                piece.rank_com.randomness().clone(),
            ))
            .await?;
        Ok(())
    }

    pub async fn recv_rank_opening(
        &mut self,
        pp: &CS::PublicParameters,
        piece: &EnemyPiece<CS>,
    ) -> Result<Rank, PlayError> {
        let Message::Opening(v, r) = self.transport.recv().await? else {
            return Err(PlayError::WrongMessageReceived("expected opening"));
        };

        if !CS::open(pp, &v, &r, &piece.rank_com) {
            return Err(PlayError::InvalidCommitmentOpening);
        }

        let value: u32 = v
            .try_into()
            .map_err(|_| PlayError::InvalidRankCommitmentValue)?;
        Rank::iter()
            .find(|rank| *rank as u32 == value)
            .ok_or(PlayError::InvalidRankCommitmentValue)
    }

    pub async fn prove_friendly_piece_can_move(
        &mut self,
        game_ctx: &mut GameContext<CS>,
        origin: Position,
    ) -> Result<(), GameError> {
        let friendly_piece = match game_ctx.pieces.get_mut(&origin) {
            Some(Piece::Friendly(piece)) => Ok(piece),
            Some(Piece::Enemy(_)) => Err(GameError::CannotMoveEnemyPiece(Player::Local)),
            None => Err(GameError::NoPieceAtOrigin),
        }?;

        self.open_move(friendly_piece).await?;
        friendly_piece.move_com.reveal();

        Ok(())
    }

    pub async fn verify_enemy_piece_can_move(
        &mut self,
        game_ctx: &mut GameContext<CS>,
        commit_ctx: &CommitmentContext<CS>,
        origin: Position,
    ) -> Result<(), GameError> {
        let enemy_piece = match game_ctx.pieces.get_mut(&origin) {
            Some(Piece::Enemy(piece)) => Ok(piece),
            Some(Piece::Friendly(_)) => Err(GameError::CannotMoveEnemyPiece(Player::Peer)),
            None => Err(GameError::NoPieceAtOrigin),
        }?;

        let can_move = self
            .recv_move_opening(commit_ctx.pp_peer(), enemy_piece)
            .await?;

        enemy_piece.can_move = Some(can_move);

        if !can_move {
            return Err(GameError::CannotMoveUnmovablePiece(Player::Peer));
        }

        Ok(())
    }

    pub async fn prove_friendly_piece_is_scout(
        &mut self,
        game_ctx: &mut GameContext<CS>,
        origin: Position,
    ) -> Result<(), GameError> {
        let friendly_piece = match game_ctx.pieces.get_mut(&origin) {
            Some(Piece::Friendly(piece)) => Ok(piece),
            Some(Piece::Enemy(_)) => Err(GameError::CannotMoveEnemyPiece(Player::Local)),
            None => Err(GameError::NoPieceAtOrigin),
        }?;

        self.open_rank(friendly_piece).await?;
        friendly_piece.rank_com.reveal();

        Ok(())
    }

    pub async fn verify_enemy_piece_is_scout(
        &mut self,
        game_ctx: &mut GameContext<CS>,
        commit_ctx: &CommitmentContext<CS>,
        origin: Position,
    ) -> Result<(), GameError> {
        let enemy_piece = match game_ctx.pieces.get_mut(&origin) {
            Some(Piece::Enemy(piece)) => Ok(piece),
            Some(Piece::Friendly(_)) => Err(GameError::CannotMoveEnemyPiece(Player::Peer)),
            None => Err(GameError::NoPieceAtOrigin),
        }?;

        let rank = self
            .recv_rank_opening(commit_ctx.pp_peer(), enemy_piece)
            .await?;

        enemy_piece.rank = Some(rank);

        if rank != Rank::Scout {
            return Err(GameError::CannotMoveNonScoutMultipleSpaces(Player::Peer));
        }

        Ok(())
    }
}

pub enum PlayOutput {
    Move,
    Battle {
        outcome: BattleOutcome,
        enemy_rank: Rank,
    },
}

pub struct MoveOutput {
    pub origin: Position,
    pub destination: Position,
}

#[derive(Debug, thiserror::Error)]
pub enum PlayError {
    #[error("immobile piece moved")]
    ImmobilePieceMoved,
    #[error("enemy piece moved")]
    EnemyPieceMoved,
    #[error("may not open enemy commitment")]
    MayNotOpenEnemyCommitment,
    #[error("may not receive friendly commitment opening")]
    MayNotReceiveFriendlyCommitmentOpening,
    #[error("wrong number of commitment openings")]
    WrongNumberOfOpenings,
    #[error("invalid commitment opening")]
    InvalidCommitmentOpening,
    #[error("invalid move commitment value")]
    InvalidMoveCommitmentValue,
    #[error("invalid rank commitment value")]
    InvalidRankCommitmentValue,
    #[error("Wrong message received: {0}")]
    WrongMessageReceived(&'static str),
    #[error("error while receiving: {0}")]
    RecvError(#[from] TransportRecvError),
    #[error("error while sending: {0}")]
    SendError(#[from] TransportSendError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        commit::pedersen::{PedersenCommitment, Value},
        model::{KnownCommitment, Rank},
        testutils::TestTransport,
    };

    #[tokio::test]
    async fn it_works() {
        let pp = PedersenCommitment::generate_public_parameters(256);

        let vm = Value::from(Rank::Marshall as u32);
        let (cm, rm) = PedersenCommitment::commit(&pp, &vm);
        let vr = Value::from(true);
        let (cr, rr) = PedersenCommitment::commit(&pp, &vr);

        let rank = Rank::Marshall;
        let move_com = KnownCommitment::new(vm, rm, cm);
        let rank_com = KnownCommitment::new(vr, rr, cr);
        let piece = FriendlyPiece::<PedersenCommitment> {
            rank,
            move_com,
            rank_com,
        };

        let mut protocol = Protocol::new(TestTransport::new());

        assert!(matches!(protocol.open_move(&piece).await, Ok(())));
        assert!(matches!(protocol.open_rank(&piece).await, Ok(())));
    }
}

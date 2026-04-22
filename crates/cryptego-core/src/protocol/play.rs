use strum::IntoEnumIterator;

use crate::{
    commit::CommitmentScheme,
    model::{BattleOutcome, EnemyPiece, FriendlyPiece, Position, Rank},
    protocol::Protocol,
    transport::{Message, Transport, TransportRecvError, TransportSendError},
};

impl<CS: CommitmentScheme, T: Transport<CS>> Protocol<CS, T> {
    pub async fn perform_move(
        &mut self,
        origin: Position,
        destination: Position,
        piece: &FriendlyPiece<CS>,
        destination_piece: Option<&EnemyPiece<CS>>,
        pp_peer: &CS::PublicParameters,
    ) -> Result<PlayOutput, PlayError> {
        // TODO: remember which commitments are already open

        self.transport
            .send(Message::Move(origin, destination))
            .await?;
        self.open_move(piece).await?;

        // TODO: if scout move, open rank

        if let Some(enemy_piece) = destination_piece {
            self.open_rank(piece).await?;
            let rank = piece.rank;
            let enemy_rank = self.recv_rank_opening(pp_peer, enemy_piece).await?;

            let outcome = rank
                .wins_battle_against(enemy_rank)
                .ok_or(PlayError::ImmobilePieceMoved)?;

            return Ok(PlayOutput::Battle {
                outcome,
                enemy_rank,
            });
        }

        Ok(PlayOutput::Move)
    }

    pub async fn receive_move(&mut self) -> Result<MoveOutput, PlayError> {
        let (origin, destination) = match self.transport.recv().await {
            Ok(Message::Move(origin, destination)) => (origin, destination),
            Ok(_) => return Err(PlayError::WrongMessageReceived("expected move")),
            Err(err) => return Err(err)?,
        };

        Ok(MoveOutput {
            origin,
            destination,
        })
    }

    async fn open_move(&mut self, piece: &FriendlyPiece<CS>) -> Result<(), PlayError> {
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
    #[error("wrong message received: {0}")]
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

use cryptego_commit::CommitmentScheme;
use strum::IntoEnumIterator;

use crate::{
    model::{BattleOutcome, EnemyPiece, FriendlyPiece, Position, Rank},
    protocol::Protocol,
    transport::{Message, Transport, TransportRecvError, TransportSendError},
};

impl<CS: CommitmentScheme, T: Transport<CS>> Protocol<CS, T> {
    pub fn perform_move(
        &mut self,
        origin: Position,
        destination: Position,
        piece: &FriendlyPiece<CS>,
        destination_piece: Option<&EnemyPiece<CS>>,
        opponent_pp: CS::PublicParameters,
    ) -> Result<PlayOutput, PlayError> {
        // TODO: remember which commitments are already open

        self.transport
            .send(Message::from_move(&(origin, destination)))?;
        self.open_move(piece)?;

        // TODO: if scout move, open rank

        if let Some(enemy_piece) = destination_piece {
            self.open_rank(piece)?;
            let rank = piece.rank;
            let enemy_rank = self.recv_rank_opening(&opponent_pp, enemy_piece)?;

            let battle_outcome = rank
                .wins_battle_against(enemy_rank)
                .ok_or(PlayError::ImmobilePieceMoved)?;

            return Ok(PlayOutput::BattleOutcome(battle_outcome));
        }

        Ok(PlayOutput::Move)
    }

    pub fn receive_move(&mut self) -> Result<MoveOutput, PlayError> {
        let mov = match self.transport.recv() {
            Ok(Message::Move(mov)) => mov,
            Ok(_) => return Err(PlayError::WrongMessageReceived("expected move")),
            Err(TransportRecvError::NoMessage) => return Err(PlayError::NoMessageReceived),
            Err(err) => return Err(err)?,
        };

        Ok(MoveOutput {
            origin: mov.0,
            destination: mov.1,
        })
    }

    fn open_move(&mut self, piece: &FriendlyPiece<CS>) -> Result<(), PlayError> {
        self.transport.send(Message::from_opening(&(
            piece.move_com.value().clone(),
            piece.move_com.randomness().clone(),
        )))?;
        Ok(())
    }

    fn recv_move_opening(
        &mut self,
        pp: &CS::PublicParameters,
        piece: &EnemyPiece<CS>,
    ) -> Result<bool, PlayError> {
        let Message::Opening(opening) = self.transport.recv()? else {
            return Err(PlayError::WrongMessageReceived("expected opening"));
        };

        let (v, r) = opening.into_owned();
        if !CS::open(pp, &v, &r, &piece.move_com) {
            return Err(PlayError::InvalidCommitmentOpening);
        }

        v.try_into()
            .map_err(|_| PlayError::InvalidMoveCommitmentValue)
    }

    fn open_rank(&mut self, piece: &FriendlyPiece<CS>) -> Result<(), PlayError> {
        self.transport.send(Message::from_opening(&(
            piece.rank_com.value().clone(),
            piece.rank_com.randomness().clone(),
        )))?;
        Ok(())
    }

    fn recv_rank_opening(
        &mut self,
        pp: &CS::PublicParameters,
        piece: &EnemyPiece<CS>,
    ) -> Result<Rank, PlayError> {
        let Message::Opening(opening) = self.transport.recv()? else {
            return Err(PlayError::WrongMessageReceived("expected opening"));
        };

        let (v, r) = opening.into_owned();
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
    BattleOutcome(BattleOutcome),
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
    #[error("no message received")]
    NoMessageReceived,
    #[error("wrong message received: {0}")]
    WrongMessageReceived(&'static str),
    #[error("error while receiving: {0}")]
    RecvError(#[from] TransportRecvError),
    #[error("error while sending: {0}")]
    SendError(#[from] TransportSendError),
}

#[cfg(test)]
mod tests {
    use cryptego_commit::pedersen::{PedersenCommitment, Value};

    use super::*;
    use crate::model::{KnownCommitment, Rank};

    struct MockTransport {}

    impl MockTransport {
        fn new() -> MockTransport {
            MockTransport {}
        }
    }

    impl<CS: CommitmentScheme> Transport<CS> for MockTransport {
        fn recv(&mut self) -> Result<Message<'_, CS>, TransportRecvError> {
            todo!()
        }

        fn send(&mut self, _message: Message<CS>) -> Result<(), TransportSendError> {
            Ok(())
        }
    }

    #[test]
    fn it_works() {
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

        let mut protocol = Protocol::new(MockTransport::new());

        assert!(matches!(protocol.open_move(&piece), Ok(())));
        assert!(matches!(protocol.open_rank(&piece), Ok(())));
    }
}

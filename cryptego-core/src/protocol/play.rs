use cryptego_commit::CommitmentScheme;
use strum::IntoEnumIterator;

use crate::{
    conn::ProtocolConnection,
    model::{EnemyPiece, FriendlyPiece, Piece, Position, Rank},
    protocol::Protocol,
};

impl<CS: CommitmentScheme, C: ProtocolConnection<CS>> Protocol<CS, C> {
    pub fn perform_move(
        &mut self,
        _origin: Position,
        _destination: Position,
        _piece: &FriendlyPiece<CS>,
        _destination_piece: Option<&EnemyPiece<CS>>,
    ) -> Result<PlayOutput, PlayError<C::Error>> {
        todo!()
    }

    pub fn receive_move(&mut self) -> Result<MoveOutput, PlayError<C::Error>> {
        todo!()
    }

    fn _open_move(&mut self, piece: &Piece<CS>) -> Result<(), PlayError<C::Error>> {
        match piece {
            Piece::Friendly(piece) => {
                self.connection.send_openings(
                    &[piece.move_com.value().clone()],
                    &[piece.move_com.randomness().clone()],
                )?;
                Ok(())
            }
            Piece::Enemy { .. } => Err(PlayError::MayNotOpenEnemyCommitment),
        }
    }

    fn _recv_move_opening(
        &mut self,
        pp: &CS::PublicParameters,
        piece: &Piece<CS>,
    ) -> Result<bool, PlayError<C::Error>> {
        match piece {
            Piece::Enemy(enemy_piece) => {
                let (mut values, mut randomness) = self.connection.recv_openings()?;

                let (Some(v), Some(r)) = (values.pop(), randomness.pop()) else {
                    return Err(PlayError::WrongNumberOfOpenings);
                };
                if !(values.is_empty() && randomness.is_empty()) {
                    return Err(PlayError::WrongNumberOfOpenings);
                }

                if !CS::open(pp, &v, &r, &enemy_piece.move_com) {
                    return Err(PlayError::InvalidCommitmentOpening);
                }

                v.try_into()
                    .map_err(|_| PlayError::InvalidMoveCommitmentValue)
            }
            Piece::Friendly { .. } => Err(PlayError::MayNotReceiveFriendlyCommitmentOpening),
        }
    }

    fn _open_rank(&mut self, piece: &Piece<CS>) -> Result<(), PlayError<C::Error>> {
        match piece {
            Piece::Friendly(piece) => {
                self.connection.send_openings(
                    &[piece.rank_com.value().clone()],
                    &[piece.rank_com.randomness().clone()],
                )?;
                Ok(())
            }
            Piece::Enemy { .. } => Err(PlayError::MayNotOpenEnemyCommitment),
        }
    }

    fn _recv_rank_opening(
        &mut self,
        pp: &CS::PublicParameters,
        piece: &Piece<CS>,
    ) -> Result<Rank, PlayError<C::Error>> {
        match piece {
            Piece::Enemy(enemy_piece) => {
                let (mut values, mut randomness) = self.connection.recv_openings()?;

                let (Some(v), Some(r)) = (values.pop(), randomness.pop()) else {
                    return Err(PlayError::WrongNumberOfOpenings);
                };

                if !(values.is_empty() && randomness.is_empty()) {
                    return Err(PlayError::WrongNumberOfOpenings);
                }

                if !CS::open(pp, &v, &r, &enemy_piece.rank_com) {
                    return Err(PlayError::InvalidCommitmentOpening);
                }

                let value: u32 = v
                    .try_into()
                    .map_err(|_| PlayError::InvalidRankCommitmentValue)?;
                Rank::iter()
                    .find(|rank| *rank as u32 == value)
                    .ok_or(PlayError::InvalidRankCommitmentValue)
            }
            Piece::Friendly { .. } => Err(PlayError::MayNotReceiveFriendlyCommitmentOpening),
        }
    }
}

pub struct PlayOutput {}

pub struct MoveOutput {}

#[derive(thiserror::Error, Debug)]
pub enum PlayError<E> {
    ImmobilePieceMoved,
    EnemyPieceMoved,
    MayNotOpenEnemyCommitment,
    MayNotReceiveFriendlyCommitmentOpening,
    WrongNumberOfOpenings,
    InvalidCommitmentOpening,
    InvalidMoveCommitmentValue,
    InvalidRankCommitmentValue,
    ConnectionFailure(#[from] E),
}

#[cfg(test)]
mod tests {
    use cryptego_commit::pedersen::{Commitment, PedersenCommitment, Value};
    use rand::thread_rng;

    use super::*;
    use crate::conn::MockProtocolConnection;
    use crate::model::Rank;
    use crate::model::{KnownCommitment, Piece};

    #[test]
    fn it_works() {
        let pp = PedersenCommitment::generate_public_parameters(256);

        let vm = Value::from(Rank::Marshall as u32);
        let (cm, rm) = PedersenCommitment::commit(&pp, &vm);
        let vr = Value::from(true);
        let (cr, rr) = PedersenCommitment::commit(&pp, &vr);

        let piece: Piece<PedersenCommitment> = Piece::new_friendly(
            Rank::Marshall,
            KnownCommitment::new(vm, rm, cm),
            KnownCommitment::new(vr, rr, cr),
        );

        let mut protocol = Protocol::new(MockProtocolConnection::new());

        protocol
            .connection
            .expect_send_openings()
            .times(1)
            .return_const(Ok(()));
        assert!(matches!(protocol._open_move(&piece), Ok(())));

        protocol.connection.checkpoint();

        protocol
            .connection
            .expect_send_openings()
            .times(1)
            .return_const(Ok(()));
        assert!(matches!(protocol._open_rank(&piece), Ok(())));
    }

    #[test]
    fn cant_open_enemy_commitments() {
        let enemy_piece: Piece<PedersenCommitment> = Piece::new_enemy(
            Commitment::random(&mut thread_rng()),
            Commitment::random(&mut thread_rng()),
        );

        let mut protocol = Protocol::new(MockProtocolConnection::new());

        assert!(matches!(
            protocol._open_move(&enemy_piece),
            Err(PlayError::MayNotOpenEnemyCommitment)
        ));
        assert!(matches!(
            protocol._open_rank(&enemy_piece),
            Err(PlayError::MayNotOpenEnemyCommitment)
        ));
    }
}

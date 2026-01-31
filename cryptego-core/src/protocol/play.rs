use std::marker::PhantomData;

use cryptego_commit::CommitmentScheme;
use strum::IntoEnumIterator;

use crate::{
    conn::ProtocolConnection,
    model::{EnemyPiece, FriendlyPiece, Piece, Position, Rank},
};

pub struct PlayProtocol<CS> {
    phantom: PhantomData<CS>,
}

impl<CS: CommitmentScheme> PlayProtocol<CS> {
    pub fn perform_move<C: ProtocolConnection<CS>>(
        _conn: &mut C,
        _origin: Position,
        _destination: Position,
        _piece: &FriendlyPiece<CS>,
        _destination_piece: Option<&EnemyPiece<CS>>,
    ) -> Result<PlayOutput, PlayError<C::Error>> {
        todo!()
    }

    pub fn receive_move<C: ProtocolConnection<CS>>(
        _conn: &mut C,
    ) -> Result<MoveOutput, PlayError<C::Error>> {
        todo!()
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

pub fn open_move<CS: CommitmentScheme, C: ProtocolConnection<CS>>(
    conn: &mut C,
    piece: &Piece<CS>,
) -> Result<(), PlayError<C::Error>> {
    match piece {
        Piece::Friendly(piece) => {
            conn.send_openings(
                &[piece.move_com.value().clone()],
                &[piece.move_com.randomness().clone()],
            )?;
            Ok(())
        }
        Piece::Enemy { .. } => Err(PlayError::MayNotOpenEnemyCommitment),
    }
}

pub fn recv_move_opening<CS: CommitmentScheme, C: ProtocolConnection<CS>>(
    conn: &mut C,
    pp: &CS::PublicParameters,
    piece: &Piece<CS>,
) -> Result<bool, PlayError<C::Error>> {
    match piece {
        Piece::Enemy(enemy_piece) => {
            let (mut values, mut randomness) = conn.recv_openings()?;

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

pub fn open_rank<CS: CommitmentScheme, C: ProtocolConnection<CS>>(
    conn: &mut C,
    piece: &Piece<CS>,
) -> Result<(), PlayError<C::Error>> {
    match piece {
        Piece::Friendly(piece) => {
            conn.send_openings(
                &[piece.rank_com.value().clone()],
                &[piece.rank_com.randomness().clone()],
            )?;
            Ok(())
        }
        Piece::Enemy { .. } => Err(PlayError::MayNotOpenEnemyCommitment),
    }
}

pub fn recv_rank_opening<CS: CommitmentScheme, C: ProtocolConnection<CS>>(
    conn: &mut C,
    pp: &CS::PublicParameters,
    piece: &Piece<CS>,
) -> Result<Rank, PlayError<C::Error>> {
    match piece {
        Piece::Enemy(enemy_piece) => {
            let (mut values, mut randomness) = conn.recv_openings()?;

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

        let mut conn = MockProtocolConnection::new();

        conn.expect_send_openings().times(1).return_const(Ok(()));
        assert!(matches!(open_move(&mut conn, &piece), Ok(())));

        conn.checkpoint();

        conn.expect_send_openings().times(1).return_const(Ok(()));
        assert!(matches!(open_rank(&mut conn, &piece), Ok(())));
    }

    #[test]
    fn cant_open_enemy_commitments() {
        let enemy_piece: Piece<PedersenCommitment> = Piece::new_enemy(
            Commitment::random(&mut thread_rng()),
            Commitment::random(&mut thread_rng()),
        );

        let mut conn = MockProtocolConnection::new();

        assert!(matches!(
            open_move(&mut conn, &enemy_piece),
            Err(PlayError::MayNotOpenEnemyCommitment)
        ));
        assert!(matches!(
            open_rank(&mut conn, &enemy_piece),
            Err(PlayError::MayNotOpenEnemyCommitment)
        ));
    }
}

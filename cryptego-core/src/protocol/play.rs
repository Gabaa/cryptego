use std::marker::PhantomData;

use strum::Display;

use crate::{
    commitment::CommitmentScheme,
    conn::ProtocolConnection,
    model::{EnemyPiece, FriendlyPiece, Piece, Position, Rank},
};

pub struct PlayProtocol<CS> {
    phantom: PhantomData<CS>,
}

impl<CS: CommitmentScheme> PlayProtocol<CS> {
    pub fn perform_move(
        conn: &mut impl ProtocolConnection<CS>,
        origin: Position,
        destination: Position,
        piece: &FriendlyPiece<CS>,
        destination_piece: Option<&EnemyPiece<CS>>,
    ) -> Result<PlayOutput, PlayError> {
        todo!()
    }

    pub fn receive_move(conn: &mut impl ProtocolConnection<CS>) -> Result<MoveOutput, PlayError> {
        todo!()
    }
}

pub struct PlayOutput {}

pub struct MoveOutput {}

#[derive(Debug, Display)]
pub enum PlayError {
    ImmobilePieceMoved,
    EnemyPieceMoved,
    MayNotOpenEnemyCommitment,
    MayNotReceiveFriendlyCommitmentOpening,
    WrongNumberOfOpenings,
    InvalidCommitmentOpening,
    InvalidMoveCommitmentValue,
    InvalidRankCommitmentValue,
}

pub fn open_move<CS: CommitmentScheme>(
    conn: &mut impl ProtocolConnection<CS>,
    piece: &Piece<CS>,
) -> Result<(), PlayError> {
    match piece {
        Piece::Friendly(piece) => {
            conn.send_openings(
                &[piece.move_com.value().clone()],
                &[piece.move_com.randomness().clone()],
            )
            .unwrap();
            Ok(())
        }
        Piece::Enemy { .. } => Err(PlayError::MayNotOpenEnemyCommitment),
    }
}

pub fn recv_move_opening<CS: CommitmentScheme>(
    conn: &mut impl ProtocolConnection<CS>,
    pp: &CS::PublicParameters,
    piece: &Piece<CS>,
) -> Result<bool, PlayError> {
    match piece {
        Piece::Enemy(enemy_piece) => {
            let (mut values, mut randomness) = conn.recv_openings().unwrap();
            if values.len() != 1 || randomness.len() != 1 {
                return Err(PlayError::WrongNumberOfOpenings);
            }

            let v = values.pop().unwrap();
            let r = randomness.pop().unwrap();

            if !CS::open(pp, &v, &r, &enemy_piece.move_com) {
                return Err(PlayError::InvalidCommitmentOpening);
            }

            v.try_into()
                .map_err(|_| PlayError::InvalidMoveCommitmentValue)
        }
        Piece::Friendly { .. } => Err(PlayError::MayNotReceiveFriendlyCommitmentOpening),
    }
}

pub fn open_rank<CS: CommitmentScheme>(
    conn: &mut impl ProtocolConnection<CS>,
    piece: &Piece<CS>,
) -> Result<(), PlayError> {
    match piece {
        Piece::Friendly(piece) => {
            conn.send_openings(
                &[piece.rank_com.value().clone()],
                &[piece.rank_com.randomness().clone()],
            )
            .unwrap();
            Ok(())
        }
        Piece::Enemy { .. } => Err(PlayError::MayNotOpenEnemyCommitment),
    }
}

pub fn recv_rank_opening<CS: CommitmentScheme>(
    conn: &mut impl ProtocolConnection<CS>,
    pp: &CS::PublicParameters,
    piece: &Piece<CS>,
) -> Result<Rank, PlayError> {
    match piece {
        Piece::Enemy(enemy_piece) => {
            let (mut values, mut randomness) = conn.recv_openings().unwrap();
            if values.len() != 1 || randomness.len() != 1 {
                return Err(PlayError::WrongNumberOfOpenings);
            }

            let v = values.pop().unwrap();
            let r = randomness.pop().unwrap();

            if !CS::open(pp, &v, &r, &enemy_piece.rank_com) {
                return Err(PlayError::InvalidCommitmentOpening);
            }

            v.try_into()
                .map_err(|_| PlayError::InvalidRankCommitmentValue)
        }
        Piece::Friendly { .. } => Err(PlayError::MayNotReceiveFriendlyCommitmentOpening),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commitment::pedersen::{Commitment, PedersenCommitment, Value};
    use crate::conn::MockProtocolConnection;
    use crate::model::Rank;
    use crate::model::{KnownCommitment, Piece};
    use rand::thread_rng;

    #[test]
    fn it_works() {
        let pp = PedersenCommitment::generate_public_parameters(256);

        let vm = Value::from(Rank::Marshall);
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

use crate::commitment::CommitmentScheme;
use crate::conn::ProtocolConnection;
use crate::model::Rank;
use crate::protocol::Piece;
use strum::Display;

#[derive(Debug, Display)]
pub enum PlayError {
    NoPieceAtOrigin,
    ImmobilePieceMoved,
    EnemyPieceMoved,
    MayNotOpenEnemyCommitment,
    MayNotReceiveFriendlyCommitmentOpening,
    WrongNumberOfOpenings,
    InvalidCommitmentOpening,
    InvalidMoveCommitmentValue,
    InvalidRankCommitmentValue,
}
//
// pub fn perform_move<CS: CommitmentScheme>(
//     pieces: &HashMap<Position, Piece<CS>>,
//     origin: Position,
//     destination: Position,
// ) -> Result<MoveResult<CS>, PlayError> {
//     match (pieces.get(&origin), pieces.get(&destination)) {
//         (None, _) => Err(PlayError::NoPieceAtOrigin),
//         (Some(Piece::Enemy { .. }), _) => Err(PlayError::EnemyPieceMoved),
//         (
//             Some(Piece::Friendly {
//                 rank: Rank::Flag | Rank::Bomb,
//                 ..
//             }),
//             _,
//         ) => Err(PlayError::ImmobilePieceMoved),
//         (
//             Some(Piece::Friendly {
//                 rank,
//                 move_com,
//                 rank_com,
//             }),
//             None,
//         ) => {
//             // TODO
//             // let x = pieces.remove(&origin).ok_or(PlayError::NoPieceAtOrigin)?;
//             //
//             // match pieces.insert(destination, x) {
//             //     None => Ok(()),
//             //     Some(_) => Ok(()),
//             // }
//
//             Err(PlayError::ImmobilePieceMoved)
//         }
//     }
// }

pub fn open_move<CS: CommitmentScheme>(
    conn: &impl ProtocolConnection<CS>,
    piece: &Piece<CS>,
) -> Result<(), PlayError> {
    match piece {
        Piece::Friendly { move_com, .. } => {
            conn.send_openings(&[move_com.value.clone()], &[move_com.randomness.clone()]);
            Ok(())
        }
        Piece::Enemy { .. } => Err(PlayError::MayNotOpenEnemyCommitment),
    }
}

pub fn recv_move_opening<CS: CommitmentScheme>(
    conn: &impl ProtocolConnection<CS>,
    pp: &CS::PublicParameters,
    piece: &Piece<CS>,
) -> Result<bool, PlayError> {
    match piece {
        Piece::Enemy { move_com, .. } => {
            let (mut values, mut randomness) = conn.recv_openings();
            if values.len() != 1 || randomness.len() != 1 {
                return Err(PlayError::WrongNumberOfOpenings);
            }

            let v = values.pop().unwrap();
            let r = randomness.pop().unwrap();

            if !CS::open(pp, &v, &r, move_com) {
                return Err(PlayError::InvalidCommitmentOpening);
            }

            v.try_into()
                .map_err(|_| PlayError::InvalidMoveCommitmentValue)
        }
        Piece::Friendly { .. } => Err(PlayError::MayNotReceiveFriendlyCommitmentOpening),
    }
}

pub fn open_rank<CS: CommitmentScheme>(
    conn: &impl ProtocolConnection<CS>,
    piece: &Piece<CS>,
) -> Result<(), PlayError> {
    match piece {
        Piece::Friendly { rank_com, .. } => {
            conn.send_openings(&[rank_com.value.clone()], &[rank_com.randomness.clone()]);
            Ok(())
        }
        Piece::Enemy { .. } => Err(PlayError::MayNotOpenEnemyCommitment),
    }
}

pub fn recv_rank_opening<CS: CommitmentScheme>(
    conn: &impl ProtocolConnection<CS>,
    pp: &CS::PublicParameters,
    piece: &Piece<CS>,
) -> Result<Rank, PlayError> {
    match piece {
        Piece::Enemy { rank_com, .. } => {
            let (mut values, mut randomness) = conn.recv_openings();
            if values.len() != 1 || randomness.len() != 1 {
                return Err(PlayError::WrongNumberOfOpenings);
            }

            let v = values.pop().unwrap();
            let r = randomness.pop().unwrap();

            if !CS::open(pp, &v, &r, rank_com) {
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
    use crate::protocol::{KnownCommitment, Piece};
    use rand::thread_rng;

    #[test]
    fn it_works() {
        let pp = PedersenCommitment::generate_public_parameters(256);

        let vm = Value::from(Rank::Marshall);
        let (cm, rm) = PedersenCommitment::commit(&pp, &vm);
        let vr = Value::from(true);
        let (cr, rr) = PedersenCommitment::commit(&pp, &vr);

        let piece = Piece::<PedersenCommitment>::Friendly {
            rank: Rank::Marshall,
            move_com: KnownCommitment {
                value: vm,
                randomness: rm,
                commitment: cm,
            },
            rank_com: KnownCommitment {
                value: vr,
                randomness: rr,
                commitment: cr,
            },
        };

        let mut conn = MockProtocolConnection::new();

        conn.expect_send_openings().times(1).return_const(());
        assert!(matches!(open_move(&conn, &piece), Ok(())));

        conn.checkpoint();

        conn.expect_send_openings().times(1).return_const(());
        assert!(matches!(open_rank(&conn, &piece), Ok(())));
    }

    #[test]
    fn cant_open_enemy_commitments() {
        let enemy_piece = Piece::<PedersenCommitment>::Enemy {
            move_com: Commitment::random(&mut thread_rng()),
            rank_com: Commitment::random(&mut thread_rng()),
        };

        let conn = MockProtocolConnection::new();

        assert!(matches!(
            open_move(&conn, &enemy_piece),
            Err(PlayError::MayNotOpenEnemyCommitment)
        ));
        assert!(matches!(
            open_rank(&conn, &enemy_piece),
            Err(PlayError::MayNotOpenEnemyCommitment)
        ));
    }
}

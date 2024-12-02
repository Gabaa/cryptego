use std::collections::HashMap;
use std::iter::zip;
use std::marker::PhantomData;
use strum::Display;

use crate::commitment::CommitmentScheme;
use crate::model::{Commitment, Piece, Rank};
use crate::protocol::ProtocolConnection;

pub type Position = (usize, usize);

pub struct SetupState<CS: CommitmentScheme> {
    pieces: [Option<Rank>; 40],
    starting_player: bool,
    phantom_data: PhantomData<CS>,
}

impl<CS: CommitmentScheme> SetupState<CS> {
    pub fn new(starting_player: bool) -> Self {
        SetupState {
            pieces: [None; 40],
            starting_player,
            phantom_data: PhantomData,
        }
    }

    pub fn add_piece(&mut self, position: Position, rank: Rank) -> Result<(), SetupError> {
        if !self.inside_area(position) {
            return Err(SetupError::OutsideStartingArea(position));
        }

        let index = self.position_to_index(position, self.starting_player);
        let existing_rank = self.pieces[index];
        if existing_rank.is_some() && existing_rank.unwrap() == rank {
            return Ok(());
        }

        let count = self
            .pieces
            .iter()
            .flat_map(|r| r.into_iter())
            .filter(|&&r| r == rank)
            .count();
        if count >= rank.placement_limit().into() {
            return Err(SetupError::TooManyWithRank(rank));
        }

        self.pieces[index] = Some(rank);

        Ok(())
    }

    fn inside_area(&self, position: Position) -> bool {
        let (x, y) = position;
        if self.starting_player {
            (0..=9).contains(&x) && (0..=3).contains(&y)
        } else {
            (0..=9).contains(&x) && (6..=9).contains(&y)
        }
    }

    fn position_to_index(&self, position: Position, starting_player: bool) -> usize {
        if starting_player {
            position.0 + position.1 * 10
        } else {
            9 - position.0 + (9 - position.1) * 10
        }
    }

    fn index_to_position(&self, index: usize, starting_player: bool) -> Position {
        if starting_player {
            (index % 10, index / 10)
        } else {
            (9 - (index % 10), 9 - (index / 10))
        }
    }

    /// Perform setup procedure.
    pub fn setup(self, conn: &impl ProtocolConnection<CS>) -> Result<GameState<CS>, SetupError> {
        if !self.ready_for_setup() {
            return Err(SetupError::NotAllPiecesHaveBeenPlaced);
        }

        let mut pieces = HashMap::new();

        if self.starting_player {
            self.send_and_prove_setup(conn, &mut pieces)?;
            self.receive_and_verify_setup(conn, &mut pieces)?;
        } else {
            self.receive_and_verify_setup(conn, &mut pieces)?;
            self.send_and_prove_setup(conn, &mut pieces)?;
        }

        let game_state = GameState::new(pieces);
        Ok(game_state)
    }

    fn send_and_prove_setup(
        &self,
        conn: &impl ProtocolConnection<CS>,
        pieces: &mut HashMap<Position, Piece<CS>>,
    ) -> Result<(), SetupError> {
        // let pp = communicator.receive_commitment_scheme_parameters();
        // if !CS::check_public_parameters(&pp) {
        //     return Err(SetupError::CommitmentSchemeParametersInvalid);
        // }
        //
        // for (&pos, &rank) in &self.pieces {
        //     let (c_m, r_m) = CS::commit(&pp, &CS::Value::from(rank.can_move() as u8));
        //
        //     let (c_r, r_r) = CS::commit(&pp, &CS::Value::from(rank as u8));
        //
        //     communicator.send_piece(pos, &c_m, &c_r);
        //
        //     let piece = Piece::Friendly {
        //         rank,
        //         move_rand: r_m,
        //         rank_rand: r_r,
        //     };
        //     pieces.insert(pos, piece);
        // }
        //
        // Ok(())

        // STAGE 1: Receive public parameters
        let pp = crate::protocol::setup::prover::receive_public_parameters(conn);

        // STAGE 2: Send rank and movement commitments
        let ranks = self.pieces.map(|r| r.unwrap());
        let rank_values = ranks.map(|r| r as isize as u8);
        let can_move = ranks.map(|r| r.can_move());
        let (rank_randomness, movement_randomness) =
            crate::protocol::setup::prover::send_commitments(conn, &pp, &rank_values, &can_move);

        debug_assert_eq!(ranks.len(), rank_randomness.len());
        debug_assert_eq!(ranks.len(), movement_randomness.len());

        zip(ranks, zip(rank_randomness, movement_randomness))
            .enumerate()
            .for_each(|(i, (rank, (rank_rand, move_rand)))| {
                let pos = self.index_to_position(i, self.starting_player);
                let piece = Piece::Friendly {
                    rank,
                    move_rand,
                    rank_rand,
                };
                pieces.insert(pos, piece);
            });

        // STAGE 3: Prove that committed ranks are valid
        crate::protocol::setup::prover::prove_correct_ranks(conn);

        // STAGE 4: Prove that committed movement values are valid
        crate::protocol::setup::prover::prove_correct_movement(conn);

        // STAGE 5: Prove that movement values match ranks
        crate::protocol::setup::prover::prove_matching_rank_and_movement(conn);

        Ok(())
    }

    fn receive_and_verify_setup(
        &self,
        conn: &impl ProtocolConnection<CS>,
        pieces: &mut HashMap<(usize, usize), Piece<CS>>,
    ) -> Result<(), SetupError> {
        // communicator.send_commitment_scheme_parameters(&pp);
        //
        // for _ in 0..40 {
        //     let (pos, c_m, c_r) = communicator.receive_piece();
        //     if pieces.contains_key(&pos) {
        //         return Err(SetupError::MultiplePiecesInSamePosition(pos));
        //     }
        //
        //     let piece = Piece::Enemy {
        //         move_com: Commitment::Closed(c_m),
        //         rank_com: Commitment::Closed(c_r),
        //     };
        //
        //     pieces.insert(pos, piece);
        // }

        // STAGE 1: Receive public parameters
        // TODO: Use bigger security parameter.
        let pp = CS::generate_public_parameters(256);
        crate::protocol::setup::verifier::send_public_parameters(conn, &pp);

        // STAGE 2: Receive rank and movement commitments
        let (rank_commitments, movement_commitments) =
            crate::protocol::setup::verifier::recv_commitments(conn);

        debug_assert_eq!(40, rank_commitments.len());
        debug_assert_eq!(40, movement_commitments.len());

        zip(rank_commitments, movement_commitments)
            .enumerate()
            .for_each(|(i, (rank_commitment, movement_commitment))| {
                let pos = self.index_to_position(i, !self.starting_player);
                let piece = Piece::Enemy {
                    move_com: Commitment::Closed(movement_commitment),
                    rank_com: Commitment::Closed(rank_commitment),
                };
                pieces.insert(pos, piece);
            });

        // STAGE 3: Verify that committed ranks are valid
        crate::protocol::setup::verifier::verify_correct_ranks(conn);

        // STAGE 4: Verify that committed movement values are valid
        crate::protocol::setup::verifier::verify_correct_movement(conn);

        // STAGE 5: Verify that movement values match ranks
        crate::protocol::setup::verifier::verify_matching_rank_and_movement(conn);

        Ok(())
    }

    fn ready_for_setup(&self) -> bool {
        self.pieces.iter().all(|rank| rank.is_some())
    }
}

#[derive(Debug, Display)]
pub enum SetupError {
    TooManyWithRank(Rank),
    OutsideStartingArea(Position),
    NotAllPiecesHaveBeenPlaced,
    CommitmentSchemeParametersInvalid,
    MultiplePiecesInSamePosition(Position),
}

#[derive(Default)]
pub struct GameState<CS: CommitmentScheme> {
    pieces: HashMap<Position, Piece<CS>>,
}

impl<CS: CommitmentScheme> GameState<CS> {
    pub fn new(pieces: HashMap<Position, Piece<CS>>) -> Self {
        GameState { pieces }
    }

    /// Perform a move.
    pub fn perform_move(
        &mut self,
        origin: Position,
        destination: Position,
    ) -> Result<(), GameError> {
        let piece_at_origin = self.pieces.get(&origin);
        match piece_at_origin {
            None => Err(GameError::NoPieceAtOrigin),
            Some(Piece::Enemy { .. }) => Err(GameError::EnemyPieceMoved),
            Some(Piece::Friendly {
                rank: Rank::Flag, ..
            }) => Err(GameError::ImmobilePieceMoved),
            Some(Piece::Friendly {
                rank: Rank::Bomb, ..
            }) => Err(GameError::ImmobilePieceMoved),
            Some(_) => {
                let x = self
                    .pieces
                    .remove(&origin)
                    .ok_or(GameError::NoPieceAtOrigin)?;

                match self.pieces.insert(destination, x) {
                    None => Ok(()),
                    Some(_) => Ok(()),
                }
            }
        }
    }
}

pub enum GameError {
    NoPieceAtOrigin,
    ImmobilePieceMoved,
    EnemyPieceMoved,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commitment::pedersen::PedersenCommitment;
    use crate::model::Rank::{
        Bomb, Captain, Colonel, Flag, General, Lieutenant, Major, Marshall, Miner, Scout, Sergeant,
        Spy,
    };
    use crate::protocol::MockProtocolConnection;
    use crypto_bigint::Uint;
    use strum::IntoEnumIterator;

    #[test]
    fn add_piece() {
        let mut state = SetupState::<PedersenCommitment>::new(true);
        assert!(state.pieces.iter().all(|p| p.is_none()));

        assert!(state.add_piece((0, 0), Bomb).is_ok());
        assert!(matches!(state.pieces[0], Some(Bomb)));

        assert!(state.add_piece((1, 2), Marshall).is_ok());
        assert!(matches!(state.pieces[21], Some(Marshall)));
    }

    #[test]
    fn add_piece_overwrite() {
        let mut state = SetupState::<PedersenCommitment>::new(true);
        assert!(state.pieces.iter().all(|p| p.is_none()));

        assert!(matches!(state.add_piece((1, 2), Miner), Ok(())));
        assert!(matches!(state.pieces[21], Some(Miner)));

        assert!(matches!(state.add_piece((1, 2), Spy), Ok(())));
        assert!(matches!(state.pieces[21], Some(Spy)));
    }

    #[test]
    fn add_piece_too_many() {
        let mut state = SetupState::<PedersenCommitment>::new(true);
        assert!(state.pieces.iter().all(|p| p.is_none()));

        assert!(matches!(state.add_piece((1, 2), Marshall), Ok(())));

        assert!(matches!(
            state.add_piece((3, 3), Marshall),
            Err(SetupError::TooManyWithRank(Marshall))
        ));
    }

    #[test]
    fn add_piece_not_too_many_in_same_position() {
        let mut state = SetupState::<PedersenCommitment>::new(true);
        assert!(state.pieces.iter().all(|p| p.is_none()));

        assert!(matches!(state.add_piece((1, 2), Marshall), Ok(())));

        assert!(matches!(state.add_piece((1, 2), Marshall), Ok(())));
    }

    #[test]
    fn add_piece_on_opponents_side() {
        let mut state = SetupState::<PedersenCommitment>::new(true);
        assert!(matches!(
            state.add_piece((9, 9), Marshall),
            Err(SetupError::OutsideStartingArea((9, 9)))
        ));

        let mut state = SetupState::<PedersenCommitment>::new(false);
        assert!(matches!(
            state.add_piece((0, 0), Marshall),
            Err(SetupError::OutsideStartingArea((0, 0)))
        ));
    }

    #[test]
    fn setup_works() {
        let mut state = SetupState::<PedersenCommitment>::new(true);

        let all_pieces: Vec<Rank> = Rank::iter()
            .flat_map(|r| vec![r; r.placement_limit() as usize].into_iter())
            .collect();

        for x in 0..10 {
            for y in 0..4 {
                let res = state.add_piece((x, y), all_pieces[x * 4 + y]);
                assert!(matches!(res, Ok(())), "Adding piece failed with {:?}", res);
            }
        }

        let mut conn = MockProtocolConnection::new();

        // As prover:
        conn.expect_recv_public_parameters()
            .return_const(PedersenCommitment::generate_public_parameters(256));
        conn.expect_send_commitments().times(2).return_const(());

        // As verifier:
        conn.expect_send_public_parameters().return_const(());
        conn.expect_recv_commitments()
            .times(2)
            .returning(|| vec![Uint::from(2u8); 40]);

        let state = state.setup(&conn).unwrap();

        assert_eq!(state.pieces.len(), 80);

        for x in 0..10 {
            for y in 0..4 {
                assert!(state.pieces.contains_key(&(x, y)));

                assert!(matches!(
                    state.pieces.get(&(x, y)),
                    Some(Piece::Friendly { .. })
                ));

                assert!(matches!(
                    state.pieces.get(&(9 - x, 9 - y)),
                    Some(Piece::Enemy { .. })
                ));
            }
        }
    }

    #[test]
    fn can_move_captain() {
        let (mut state, conn) = default_game_state().unwrap();

        let res = state.pieces.get(&(0, 3));
        assert!(
            matches!(res, Some(Piece::Friendly { rank: Captain, .. }),),
            "expected friendly captain, got {:?}",
            res
        );
        assert!(state.pieces.get(&(0, 4)).is_none());

        assert!(state.perform_move((0, 3), (0, 4)).is_ok());
        assert!(state.pieces.get(&(0, 3)).is_none());
        assert!(matches!(
            state.pieces.get(&(0, 4)),
            Some(Piece::Friendly { rank: Captain, .. })
        ));
    }

    #[test]
    fn cannot_move_bomb() {
        let (mut state, _) = default_game_state().unwrap();

        // Move Scout up
        assert!(state.perform_move((1, 3), (1, 4)).is_ok());
        // Move Sergeant up
        assert!(state.perform_move((1, 2), (1, 3)).is_ok());
        // Move Bomb up
        assert!(matches!(
            state.perform_move((1, 1), (1, 2)),
            Err(GameError::ImmobilePieceMoved)
        ));
    }

    #[test]
    fn cannot_move_enemy() {
        let (mut state, _) = default_game_state().unwrap();

        assert!(matches!(
            state.perform_move((0, 6), (0, 5)),
            Err(GameError::EnemyPieceMoved)
        ));
    }

    #[test]
    fn cannot_move_nothing() {
        let (mut state, _) = default_game_state().unwrap();

        assert!(matches!(
            state.perform_move((0, 4), (0, 5)),
            Err(GameError::NoPieceAtOrigin),
        ))
    }

    #[rustfmt::skip]
    const DEFAULT_PIECE_SETUP: [Rank; 40] = [
        Scout,      Miner,    Bomb,     Scout,      Miner,   Bomb,       Flag,  Bomb,       Miner,   Miner,
        Sergeant,   Bomb,     Sergeant, Major,      Colonel, Lieutenant, Bomb,  Lieutenant, Captain, Sergeant,
        Lieutenant, Sergeant, Bomb,     Spy,        General, Scout,      Major, Major,      Colonel, Scout,
        Captain,    Scout,    Scout,    Lieutenant, Scout,   Captain,    Miner, Marshall,   Scout,   Captain,
    ];

    fn default_setup_state() -> Result<SetupState<PedersenCommitment>, SetupError> {
        let mut state = SetupState::new(true);

        for x in 0..10 {
            for y in 0..4 {
                state.add_piece((x, y), DEFAULT_PIECE_SETUP[x + y * 10])?;
            }
        }

        Ok(state)
    }

    fn default_game_state() -> Result<
        (
            GameState<PedersenCommitment>,
            MockProtocolConnection<PedersenCommitment>,
        ),
        SetupError,
    > {
        let state = default_setup_state()?;

        let mut conn = MockProtocolConnection::new();

        // As prover:
        conn.expect_recv_public_parameters()
            .return_const(PedersenCommitment::generate_public_parameters(256));
        conn.expect_send_commitments().times(2).return_const(());

        // As verifier:
        conn.expect_send_public_parameters().return_const(());
        conn.expect_recv_commitments()
            .times(2)
            .returning(|| vec![Uint::from(2u8); 40]);

        let res = state.setup(&conn);
        conn.checkpoint();
        res.map(|state| (state, conn))
    }
}

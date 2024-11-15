use std::collections::HashMap;
use std::marker::PhantomData;
use strum::Display;

use crate::commitment::CommitmentScheme;
use crate::model::Commitment;
use crate::{
    communication::Communicator,
    model::{Piece, Rank},
};

pub type Position = (usize, usize);

#[derive(Default)]
pub struct SetupState<CS: CommitmentScheme> {
    pieces: HashMap<Position, Rank>,
    starting_player: bool,
    phantom_data: PhantomData<CS>,
}

impl<CS: CommitmentScheme> SetupState<CS> {
    pub fn add_piece(&mut self, position: Position, rank: Rank) -> Result<(), SetupError> {
        if !self.inside_area(position) {
            return Err(SetupError::OutsideStartingArea(position));
        }

        let existing_rank = self.pieces.get(&position);
        if existing_rank.is_some() && *existing_rank.unwrap() == rank {
            return Ok(());
        }

        let count = self.pieces.values().filter(|&&r| r == rank).count();
        if count >= rank.placement_limit().into() {
            return Err(SetupError::TooManyWithRank(rank));
        }

        self.pieces.insert(position, rank);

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

    /// Perform setup procedure.
    pub fn setup(
        self,
        mut communicator: impl Communicator<CS>,
    ) -> Result<GameState<CS>, SetupError> {
        if !self.ready_for_setup() {
            return Err(SetupError::NotAllPiecesHaveBeenPlaced);
        }

        let mut pieces = HashMap::new();

        if self.starting_player {
            self.compute_and_send_piece_setup(&mut communicator, &mut pieces)?;
            self.receive_piece_setup(&mut communicator, &mut pieces)?;
        } else {
            self.receive_piece_setup(&mut communicator, &mut pieces)?;
            self.compute_and_send_piece_setup(&mut communicator, &mut pieces)?;
        }

        let game_state = GameState::new(pieces);
        Ok(game_state)
    }

    fn compute_and_send_piece_setup(
        &self,
        communicator: &mut impl Communicator<CS>,
        pieces: &mut HashMap<(usize, usize), Piece<CS>>,
    ) -> Result<(), SetupError> {
        let pp = communicator.receive_commitment_scheme_parameters();
        if !CS::check_public_parameters(&pp) {
            return Err(SetupError::CommitmentSchemeParametersInvalid);
        }

        for (&pos, &rank) in &self.pieces {
            let (c_m, r_m) = CS::commit(&pp, &CS::Value::from(rank.can_move() as u8));

            let (c_r, r_r) = CS::commit(&pp, &CS::Value::from(rank as u8));

            communicator.send_piece(pos, &c_m, &c_r);

            let piece = Piece::Friendly {
                rank,
                move_rand: r_m,
                rank_rand: r_r,
            };
            pieces.insert(pos, piece);
        }

        Ok(())
    }

    fn receive_piece_setup(
        &self,
        communicator: &mut impl Communicator<CS>,
        pieces: &mut HashMap<(usize, usize), Piece<CS>>,
    ) -> Result<(), SetupError> {
        // TODO: Use bigger security parameter.
        let pp = CS::generate_public_parameters(256);
        communicator.send_commitment_scheme_parameters(&pp);

        for _ in 0..40 {
            let (pos, c_m, c_r) = communicator.receive_piece();
            if pieces.contains_key(&pos) {
                return Err(SetupError::MultiplePiecesInSamePosition(pos));
            }

            let piece = Piece::Enemy {
                move_com: Commitment::Closed(c_m),
                rank_com: Commitment::Closed(c_r),
            };

            pieces.insert(pos, piece);
        }

        Ok(())
    }

    fn ready_for_setup(&self) -> bool {
        (0..10).all(|x| (0..4).all(|y| self.pieces.contains_key(&(x, y))))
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
    pub fn perform_move(&mut self, _from_pos: Position, _to_pos: Position) {}
}

#[cfg(test)]
mod tests {
    use crate::commitment::pedersen::PedersenCommitment;
    use crate::communication::test_tools::TestCommunicator;
    use strum::IntoEnumIterator;

    use super::*;

    #[test]
    fn test_add_piece() {
        let mut s = SetupState::<PedersenCommitment> {
            starting_player: true,
            ..Default::default()
        };
        assert!(s.pieces.is_empty());

        let res = s.add_piece((0, 0), Rank::Bomb);
        assert!(matches!(res, Ok(())));
        assert!(matches!(s.pieces.get(&(0, 0)), Some(Rank::Bomb)));

        let res = s.add_piece((1, 2), Rank::Marshall);
        assert!(matches!(res, Ok(())));
        assert!(matches!(s.pieces.get(&(1, 2)), Some(Rank::Marshall)));
    }

    #[test]
    fn test_add_piece_overwrite() {
        let mut s = SetupState::<PedersenCommitment> {
            starting_player: true,
            ..Default::default()
        };
        assert!(s.pieces.is_empty());

        let res = s.add_piece((1, 2), Rank::Miner);
        assert!(matches!(res, Ok(())));
        assert!(matches!(s.pieces.get(&(1, 2)), Some(Rank::Miner)));

        let res = s.add_piece((1, 2), Rank::Spy);
        assert!(matches!(res, Ok(())));
        assert!(matches!(s.pieces.get(&(1, 2)), Some(Rank::Spy)));
    }

    #[test]
    fn test_add_piece_too_many() {
        let mut s = SetupState::<PedersenCommitment> {
            starting_player: true,
            ..Default::default()
        };
        assert!(s.pieces.is_empty());

        assert!(matches!(s.add_piece((1, 2), Rank::Marshall), Ok(())));

        assert!(matches!(
            s.add_piece((3, 3), Rank::Marshall),
            Err(SetupError::TooManyWithRank(Rank::Marshall))
        ));
    }

    #[test]
    fn test_add_piece_not_too_many_in_same_position() {
        let mut s = SetupState::<PedersenCommitment> {
            starting_player: true,
            ..Default::default()
        };
        assert!(s.pieces.is_empty());

        assert!(matches!(s.add_piece((1, 2), Rank::Marshall), Ok(())));

        assert!(matches!(s.add_piece((1, 2), Rank::Marshall), Ok(())));
    }

    #[test]
    fn test_add_piece_on_opponents_side() {
        let mut s = SetupState::<PedersenCommitment> {
            starting_player: true,
            ..Default::default()
        };
        assert!(matches!(
            s.add_piece((9, 9), Rank::Marshall),
            Err(SetupError::OutsideStartingArea((9, 9)))
        ));

        let mut s = SetupState::<PedersenCommitment> {
            starting_player: false,
            ..Default::default()
        };
        assert!(matches!(
            s.add_piece((0, 0), Rank::Marshall),
            Err(SetupError::OutsideStartingArea((0, 0)))
        ));
    }

    #[test]
    fn test_setup() {
        let mut state = SetupState {
            starting_player: true,
            ..Default::default()
        };

        let all_pieces: Vec<Rank> = Rank::iter()
            .flat_map(|r| vec![r; r.placement_limit() as usize].into_iter())
            .collect();

        for x in 0..10 {
            for y in 0..4 {
                let res = state.add_piece((x, y), all_pieces[x * 4 + y]);
                assert!(matches!(res, Ok(())), "Adding piece failed with {:?}", res);
            }
        }

        let state = state.setup(TestCommunicator::new(true)).unwrap();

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
}

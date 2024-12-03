use std::collections::HashMap;
use std::iter::zip;
use std::marker::PhantomData;
use strum::Display;

use crate::commitment::AdditiveCommitmentScheme;
use crate::model::Rank;
use crate::protocol::ProtocolConnection;
use crate::state::game::GameState;
use crate::state::{Commitment, KnownCommitment, Piece, Position};

pub struct SetupState<CS: AdditiveCommitmentScheme> {
    pieces: [Option<Rank>; 40],
    starting_player: bool,
    phantom_data: PhantomData<CS>,
}

impl<CS: AdditiveCommitmentScheme> SetupState<CS> {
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
        // Safe, since we have already checked that we are ready for setup.
        let ranks = self.pieces.map(|r| r.unwrap());

        // Get public parameters
        let pp = conn.recv_public_parameters();

        // Create commitments
        let known_rank_commitments = ranks.map(|rank| {
            let value = CS::Value::from(rank as isize as u8);
            let (commitment, randomness) = CS::commit(&pp, &value);
            KnownCommitment::<CS> {
                value,
                randomness,
                commitment,
            }
        });
        let known_move_commitments = ranks.map(|rank| {
            let value = CS::Value::from(rank.can_move() as u8);
            let (commitment, randomness) = CS::commit(&pp, &value);
            KnownCommitment::<CS> {
                value,
                randomness,
                commitment,
            }
        });

        // Send commitments
        let rank_commitments = known_rank_commitments
            .iter()
            .map(|c| c.commitment.clone())
            .collect::<Vec<_>>();
        conn.send_commitments(&rank_commitments);
        let move_commitments = known_move_commitments
            .iter()
            .map(|c| c.commitment.clone())
            .collect::<Vec<_>>();
        conn.send_commitments(&move_commitments);

        // Store pieces
        zip(ranks, zip(known_rank_commitments, known_move_commitments))
            .enumerate()
            .for_each(|(i, (rank, (rank_com, move_com)))| {
                pieces.insert(
                    self.index_to_position(i, self.starting_player),
                    Piece::Friendly {
                        rank,
                        move_com,
                        rank_com,
                    },
                );
            });

        // TODO: Prove correctness

        Ok(())
    }

    fn receive_and_verify_setup(
        &self,
        conn: &impl ProtocolConnection<CS>,
        pieces: &mut HashMap<(usize, usize), Piece<CS>>,
    ) -> Result<(), SetupError> {
        // Generate and send public parameters
        let pp = CS::generate_public_parameters(256);
        conn.send_public_parameters(&pp);

        // Receive commitments
        let rank_commitments = conn.recv_commitments();
        let move_commitments = conn.recv_commitments();

        // Store pieces
        zip(rank_commitments, move_commitments)
            .enumerate()
            .for_each(|(i, (rank_com, move_com))| {
                pieces.insert(
                    self.index_to_position(i, !self.starting_player),
                    Piece::Enemy {
                        move_com: Commitment::Closed(move_com),
                        rank_com: Commitment::Closed(rank_com),
                    },
                );
            });

        // TODO: Verify correctness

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commitment::pedersen::PedersenCommitment;
    use crate::commitment::CommitmentScheme;
    use crate::model::Rank::{Bomb, Marshall, Miner, Spy};
    use crate::protocol::MockProtocolConnection;
    use crate::state::test_tools::DEFAULT_PIECE_SETUP;
    use crypto_bigint::Uint;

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

        for x in 0..10 {
            for y in 0..4 {
                let res = state.add_piece((x, y), DEFAULT_PIECE_SETUP[x * 4 + y]);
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

        assert_eq!(state.pieces_left(), 80);

        for x in 0..10 {
            for y in 0..4 {
                let piece = state.piece_at(&(x, y));
                assert!(matches!(piece, Some(Piece::Friendly { .. })));
                let opposite_piece = state.piece_at(&(9 - x, 9 - y));
                assert!(matches!(opposite_piece, Some(Piece::Enemy { .. })));
            }
        }
    }
}

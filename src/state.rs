use std::collections::HashMap;
use std::marker::PhantomData;
use strum::Display;

use crate::commitment::CommitmentScheme;
use crate::model::{Piece, Rank};
use crate::protocol::{ProtocolReceiver, ProtocolSender};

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

        let index = self.position_to_index(position);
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

    fn position_to_index(&self, position: Position) -> usize {
        if self.starting_player {
            position.0 + position.1 * 10
        } else {
            9 - position.0 + (9 - position.1) * 10
        }
    }

    /// Perform setup procedure.
    pub fn setup(
        self,
        sender: &impl ProtocolSender<CS>,
        receiver: &impl ProtocolReceiver<CS>,
    ) -> Result<GameState<CS>, SetupError> {
        if !self.ready_for_setup() {
            return Err(SetupError::NotAllPiecesHaveBeenPlaced);
        }

        let mut pieces = HashMap::new();

        if self.starting_player {
            self.send_and_prove_setup(sender, receiver)?;
            self.receive_and_verify_setup(sender, receiver, &mut pieces)?;
        } else {
            self.receive_and_verify_setup(sender, receiver, &mut pieces)?;
            self.send_and_prove_setup(sender, receiver)?;
        }

        let game_state = GameState::new(pieces);
        Ok(game_state)
    }

    fn send_and_prove_setup(
        &self,
        sender: &impl ProtocolSender<CS>,
        receiver: &impl ProtocolReceiver<CS>,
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
        let pp = crate::protocol::setup::prover::receive_public_parameters(receiver);

        // STAGE 2: Send rank and movement commitments
        let ranks = self.pieces.map(|r| r.unwrap() as isize as u8);
        let can_move = self.pieces.map(|r| r.unwrap().can_move());
        let (rank_randomness, movement_randomness) =
            crate::protocol::setup::prover::send_commitments(sender, &pp, &ranks, &can_move);

        // STAGE 3: Prove that committed ranks are valid
        crate::protocol::setup::prover::prove_correct_ranks();

        // STAGE 4: Prove that committed movement values are valid
        crate::protocol::setup::prover::prove_correct_movement();

        // STAGE 5: Prove that movement values match ranks
        crate::protocol::setup::prover::prove_matching_rank_and_movement();

        Ok(())
    }

    fn receive_and_verify_setup(
        &self,
        sender: &impl ProtocolSender<CS>,
        receiver: &impl ProtocolReceiver<CS>,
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
        crate::protocol::setup::verifier::send_public_parameters(sender, &pp);

        // STAGE 2: Receive rank and movement commitments
        crate::protocol::setup::verifier::recv_commitments();

        // STAGE 3: Verify that committed ranks are valid
        crate::protocol::setup::verifier::verify_correct_ranks();

        // STAGE 4: Verify that committed movement values are valid
        crate::protocol::setup::verifier::verify_correct_movement();

        // STAGE 5: Verify that movement values match ranks
        crate::protocol::setup::verifier::verify_matching_rank_and_movement();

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
    use crate::protocol::testing::TestCommunicator;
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

        let communicator = TestCommunicator::new();
        let state = state.setup(&communicator, &communicator).unwrap();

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
        let mut state = default_game_state().unwrap();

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
        let mut state = default_game_state().unwrap();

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
        let mut state = default_game_state().unwrap();

        assert!(matches!(
            state.perform_move((0, 6), (0, 5)),
            Err(GameError::EnemyPieceMoved)
        ));
    }

    #[test]
    fn cannot_move_nothing() {
        let mut state = default_game_state().unwrap();

        assert!(matches!(
            state.perform_move((0, 4), (0, 5)),
            Err(GameError::NoPieceAtOrigin),
        ))
    }

    fn default_game_state() -> Result<GameState<PedersenCommitment>, SetupError> {
        let mut state = SetupState::new(true);

        #[rustfmt::skip]
        let pieces = vec![
            vec![Captain,    Scout,    Scout,    Lieutenant, Scout,   Captain,    Miner, Marshall,   Scout,   Captain ],
            vec![Lieutenant, Sergeant, Bomb,     Spy,        General, Scout,      Major, Major,      Colonel, Scout   ],
            vec![Sergeant,   Bomb,     Sergeant, Major,      Colonel, Lieutenant, Bomb,  Lieutenant, Captain, Sergeant],
            vec![Scout,      Miner,    Bomb,     Scout,      Miner,   Bomb,       Flag,  Bomb,       Miner,   Miner   ],
        ];

        for x in 0..10 {
            for y in 0..4 {
                // Note the inversion of the y-index.
                state.add_piece((x, y), pieces[3 - y][x])?;
            }
        }

        let communicator = TestCommunicator::new();
        state.setup(&communicator, &communicator)
    }
}

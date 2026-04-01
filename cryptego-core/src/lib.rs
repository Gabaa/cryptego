pub mod game;
pub mod model;
pub mod protocol;
pub mod transport;

#[cfg(test)]
mod testutils {
    use std::{
        collections::{HashMap, VecDeque},
        ops::Add,
        result::Result,
        sync::{Arc, Mutex},
    };

    use cryptego_commit::{AdditiveCommitmentScheme, CommitmentScheme};
    use serde::{Deserialize, Serialize};

    use crate::{
        model::{KnownCommitment, Piece, Position, Rank},
        protocol::setup::SetupOutput,
        transport::{Message, Transport},
    };

    pub struct TestTransport<'a, CS: CommitmentScheme> {
        pub message_queue: Arc<Mutex<VecDeque<Message<'a, CS>>>>,
    }

    impl<'a, CS: CommitmentScheme> Transport<CS> for TestTransport<'a, CS> {
        type Error = TestTransportError;

        fn recv(&mut self) -> Result<Message<'_, CS>, Self::Error> {
            self.message_queue
                .lock()
                .unwrap()
                .pop_front()
                .ok_or(TestTransportError::NoMessage)
        }

        fn send(&mut self, _message: Message<CS>) -> Result<(), Self::Error> {
            Ok(())
        }
    }

    #[derive(Debug, thiserror::Error)]
    pub enum TestTransportError {
        #[error("no message")]
        NoMessage,
    }

    #[derive(Debug, Default)]
    pub struct TestCommitmentScheme {}

    impl CommitmentScheme for TestCommitmentScheme {
        type Randomness = ();
        type Commitment = TestCommitment;
        type Value = TestCommitmentValue;
        type PublicParameters = ();

        fn generate_public_parameters(_security_parameter: usize) -> Self::PublicParameters {}

        fn check_public_parameters(_pp: &Self::PublicParameters) -> bool {
            true
        }

        fn commit_with_randomness(
            _pp: &Self::PublicParameters,
            value: &Self::Value,
            _randomness: &Self::Randomness,
        ) -> Self::Commitment {
            TestCommitment(value.0)
        }

        fn commit(
            _pp: &Self::PublicParameters,
            value: &Self::Value,
        ) -> (Self::Commitment, Self::Randomness) {
            (TestCommitment(value.0), ())
        }
    }

    impl AdditiveCommitmentScheme for TestCommitmentScheme {
        fn add_values(
            _pp: &Self::PublicParameters,
            v1: &Self::Value,
            v2: &Self::Value,
        ) -> Self::Value {
            TestCommitmentValue(v1.0 + v2.0)
        }

        fn add_randomness(
            _pp: &Self::PublicParameters,
            _r1: &Self::Randomness,
            _r2: &Self::Randomness,
        ) -> Self::Randomness {
        }

        fn add_commitments(
            _pp: &Self::PublicParameters,
            c: &Self::Commitment,
            d: &Self::Commitment,
        ) -> Self::Commitment {
            TestCommitment(c.0 + d.0)
        }
    }

    #[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
    pub struct TestCommitment(u32);

    #[derive(Debug, Serialize, Deserialize, PartialEq, Eq, Hash, Clone)]
    pub struct TestCommitmentValue(u32);

    impl Add for TestCommitmentValue {
        type Output = TestCommitmentValue;

        fn add(self, rhs: Self) -> Self::Output {
            TestCommitmentValue(self.0 + rhs.0)
        }
    }

    impl From<bool> for TestCommitmentValue {
        fn from(value: bool) -> Self {
            TestCommitmentValue(value as u32)
        }
    }

    impl From<u32> for TestCommitmentValue {
        fn from(value: u32) -> Self {
            TestCommitmentValue(value)
        }
    }

    impl TryFrom<TestCommitmentValue> for bool {
        type Error = TestCommitmentSchemeError;

        fn try_from(value: TestCommitmentValue) -> Result<Self, Self::Error> {
            if value.0 == 0 {
                Ok(false)
            } else if value.0 == 1 {
                Ok(true)
            } else {
                Err(TestCommitmentSchemeError::NotBool)
            }
        }
    }

    impl From<TestCommitmentValue> for u32 {
        fn from(value: TestCommitmentValue) -> Self {
            value.0
        }
    }

    #[derive(Debug, thiserror::Error)]
    pub enum TestCommitmentSchemeError {
        #[error("value is not a bool")]
        NotBool,
    }

    pub fn make_setup_output(
        pieces: impl Into<HashMap<Position, Piece<TestCommitmentScheme>>>,
    ) -> SetupOutput<TestCommitmentScheme> {
        SetupOutput {
            pp: (),
            opponent_pp: (),
            piece_map: pieces.into(),
        }
    }

    pub fn friendly_piece(rank: Rank) -> Piece<TestCommitmentScheme> {
        Piece::new_friendly(
            rank,
            KnownCommitment::new(
                TestCommitmentValue(rank.can_move() as u32),
                (),
                TestCommitment(rank.can_move() as u32),
            ),
            KnownCommitment::new(
                TestCommitmentValue(rank as u32),
                (),
                TestCommitment(rank as u32),
            ),
        )
    }

    pub fn enemy_piece(rank: Rank) -> Piece<TestCommitmentScheme> {
        Piece::new_enemy(
            TestCommitment(rank.can_move() as u32),
            TestCommitment(rank as u32),
        )
    }
}

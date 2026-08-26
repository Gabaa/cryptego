pub mod game;
pub mod model;
pub mod protocol;
pub mod transport;

pub use cryptego_commit as commit;

#[cfg(test)]
mod testutils {
    use std::{
        collections::{HashMap, VecDeque},
        ops::Add,
        result::Result,
        sync::Arc,
    };

    use async_trait::async_trait;
    use serde::{Deserialize, Serialize};
    use tokio::sync::Mutex;

    use crate::{
        commit::{AdditiveCommitmentScheme, CommitmentScheme},
        model::{KnownCommitment, Piece, Position, Rank},
        protocol::setup::SetupOutput,
        transport::{
            Message, Transport, TransportCloseError, TransportRecvError, TransportSendError,
        },
    };

    pub struct TestTransport<CS: CommitmentScheme> {
        pub message_queue: Arc<Mutex<VecDeque<Message<CS>>>>,
    }

    impl<CS: CommitmentScheme> TestTransport<CS> {
        pub fn new() -> Self {
            TestTransport {
                message_queue: Arc::new(Mutex::new(VecDeque::new())),
            }
        }
    }

    #[async_trait]
    impl<CS: CommitmentScheme> Transport<CS> for TestTransport<CS> {
        async fn recv(&mut self) -> Result<Message<CS>, TransportRecvError> {
            loop {
                let mut queue = self.message_queue.lock().await;

                match queue.pop_front() {
                    Some(message) => return Ok(message),
                    None => tokio::task::yield_now().await,
                }
            }
        }

        async fn send(&mut self, _message: Message<CS>) -> Result<(), TransportSendError> {
            Ok(())
        }

        async fn close(&mut self) -> Result<(), TransportCloseError> {
            Ok(())
        }

        fn peer_addr(&self) -> String {
            "hello!".to_owned()
        }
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
    pub struct TestCommitment(pub u32);

    #[derive(Debug, Serialize, Deserialize, PartialEq, Eq, Hash, Clone)]
    pub struct TestCommitmentValue(pub u32);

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
        is_starting_player: bool,
    ) -> SetupOutput<TestCommitmentScheme> {
        SetupOutput {
            pp_own: (),
            pp_peer: (),
            piece_map: pieces.into(),
            is_starting_player,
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

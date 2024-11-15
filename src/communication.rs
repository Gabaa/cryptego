use crate::commitment::CommitmentScheme;
use crate::state::Position;

pub trait Communicator<CS: CommitmentScheme> {
    fn send_commitment_scheme_parameters(&mut self, pp: &CS::PublicParameters);
    fn receive_commitment_scheme_parameters(&mut self) -> CS::PublicParameters;
    fn send_piece(&mut self, pos: Position, c_m: &CS::Commitment, c_r: &CS::Commitment);
    fn receive_piece(&mut self) -> (Position, CS::Commitment, CS::Commitment);
}

#[cfg(test)]
pub mod test_tools {
    use super::*;
    use crate::commitment::pedersen::{ParameterSet, PedersenCommitment};
    use crate::commitment::CommitmentScheme;
    use crypto_bigint::{NonZero, RandomMod, Uint, U512};
    use rand::rngs::OsRng;

    pub struct TestCommunicator {
        i: usize,
        is_starting_player: bool,
        received_pp: Option<ParameterSet>,
    }

    impl TestCommunicator {
        pub fn new(is_starting_player: bool) -> Self {
            TestCommunicator {
                i: 0,
                is_starting_player,
                received_pp: None,
            }
        }
    }

    impl Communicator<PedersenCommitment> for TestCommunicator {
        fn send_commitment_scheme_parameters(&mut self, pp: &ParameterSet) {
            self.received_pp = Some(pp.to_owned());
        }

        fn receive_commitment_scheme_parameters(&mut self) -> ParameterSet {
            PedersenCommitment::generate_public_parameters(256)
        }

        fn send_piece(&mut self, _pos: Position, _c_m: &U512, _c_r: &U512) {}

        fn receive_piece(&mut self) -> (Position, U512, U512) {
            assert!(self.i <= 40);

            let pos = if self.is_starting_player {
                (9 - (self.i % 10), 9 - (self.i / 10))
            } else {
                (self.i % 10, self.i / 10)
            };

            let q = self.received_pp.as_ref().unwrap().q();
            let c_m = Uint::random_mod(&mut OsRng, &NonZero::from_uint(*q));
            let c_r = Uint::random_mod(&mut OsRng, &NonZero::from_uint(*q));

            self.i += 1;

            (pos, c_m, c_r)
        }
    }
}

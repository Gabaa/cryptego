use crypto_bigint::U512;

use crate::commitment::pedersen::ParameterSet;
use crate::state::Position;

pub trait Communicator {
    fn send_commitment_scheme_parameters(&mut self, pp: &ParameterSet);
    fn receive_commitment_scheme_parameters(&mut self) -> ParameterSet;
    fn send_piece(&mut self, pos: Position, c_m: &U512, c_r: &U512);
    fn receive_piece(&mut self) -> (Position, U512, U512);
}

#[cfg(test)]
pub mod test_tools {
    use crate::commitment::pedersen::PedersenCommitment;
    use crate::commitment::CommitmentScheme;
    use crypto_bigint::{NonZero, RandomMod, U512};
    use rand::rngs::OsRng;

    use super::*;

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

    impl Communicator for TestCommunicator {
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

            let p = self.received_pp.as_ref().unwrap().p();
            let c_m = U512::random_mod(&mut OsRng, &NonZero::from_uint(*p));
            let c_r = U512::random_mod(&mut OsRng, &NonZero::from_uint(*p));

            self.i += 1;

            (pos, c_m, c_r)
        }
    }
}

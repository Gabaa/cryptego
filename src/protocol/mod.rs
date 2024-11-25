use crate::commitment::CommitmentScheme;

pub mod setup;

pub trait ProtocolReceiver<CS: CommitmentScheme> {
    fn recv_public_parameters(&self) -> CS::PublicParameters;
    fn recv_commitment(&self) -> CS::Commitment;
    fn recv_commitments(&self) -> Vec<CS::Commitment>;
}

pub trait ProtocolSender<CS: CommitmentScheme> {
    fn send_public_parameters(&self, parameters: &CS::PublicParameters);
    fn send_commitment(&self, commitment: &CS::Commitment);
    fn send_commitments(&self, commitment: &[CS::Commitment]);
}

#[cfg(test)]
pub(crate) mod testing {
    use crate::commitment::CommitmentScheme;
    use crate::protocol::{ProtocolReceiver, ProtocolSender};
    use std::sync::Mutex;

    pub struct TestCommunicator<CS: CommitmentScheme> {
        received_pp: Mutex<Option<CS::PublicParameters>>,
    }

    impl<CS: CommitmentScheme> TestCommunicator<CS> {
        pub fn new() -> TestCommunicator<CS> {
            TestCommunicator {
                received_pp: Mutex::new(None),
            }
        }
    }

    impl<CS: CommitmentScheme> ProtocolReceiver<CS> for TestCommunicator<CS> {
        fn recv_public_parameters(&self) -> CS::PublicParameters {
            CS::generate_public_parameters(128)
        }

        fn recv_commitment(&self) -> CS::Commitment {
            CS::commit(
                self.received_pp.lock().unwrap().as_ref().unwrap(),
                &CS::Value::from(0),
            )
            .0
        }

        fn recv_commitments(&self) -> Vec<CS::Commitment> {
            (0..40).map(|_| self.recv_commitment()).collect()
        }
    }

    impl<CS: CommitmentScheme> ProtocolSender<CS> for TestCommunicator<CS> {
        fn send_public_parameters(&self, parameters: &CS::PublicParameters) {
            let mut pp = self.received_pp.lock().unwrap();
            *pp = Some((*parameters).clone());
        }

        fn send_commitment(&self, _commitment: &CS::Commitment) {}

        fn send_commitments(&self, _commitments: &[CS::Commitment]) {}
    }
}

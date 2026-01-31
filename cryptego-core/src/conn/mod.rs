use crate::commitment::CommitmentScheme;
use crate::protocol::poscv::VerifierChoice;

#[cfg_attr(test, mockall::automock)]
pub trait ProtocolConnection<CS: CommitmentScheme> {
    fn recv_public_parameters(&mut self) -> CS::PublicParameters;
    fn recv_commitments(&mut self) -> Vec<CS::Commitment>;
    fn recv_choice(&mut self) -> VerifierChoice;
    fn recv_openings(&mut self) -> (Vec<CS::Value>, Vec<CS::Randomness>);
    fn recv_permutation(&mut self) -> Vec<usize>;
    fn recv_randomness(&mut self) -> Vec<CS::Randomness>;

    fn send_public_parameters(&mut self, parameters: &CS::PublicParameters);
    fn send_commitments(&mut self, commitments: &[CS::Commitment]);
    fn send_choice(&mut self, choice: VerifierChoice);
    fn send_openings(&mut self, values: &[CS::Value], randomness: &[CS::Randomness]);
    fn send_permutation(&mut self, permutation: &[usize]);
    fn send_randomness(&mut self, randomness: &[CS::Randomness]);
}

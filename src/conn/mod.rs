use crate::commitment::CommitmentScheme;
#[cfg(test)]
use mockall::automock;

#[cfg_attr(test, automock)]
pub trait ProtocolConnection<CS: CommitmentScheme> {
    fn recv_public_parameters(&self) -> CS::PublicParameters;
    fn recv_commitments(&self) -> Vec<CS::Commitment>;
    fn recv_choice(&self) -> VerifierChoice;
    fn recv_openings(&self) -> (Vec<CS::Value>, Vec<CS::Randomness>);
    fn recv_permutation(&self) -> Vec<usize>;

    fn send_public_parameters(&self, parameters: &CS::PublicParameters);
    fn send_commitments(&self, commitment: &[CS::Commitment]);
    fn send_choice(&self, choice: VerifierChoice);
    fn send_openings(&self, values: &[CS::Value], randomness: &[CS::Randomness]);
    fn send_permutation(&self, permutation: &[usize]);
}

#[derive(Clone, Copy)]
pub enum VerifierChoice {
    RevealPermutationAndBlinding,
    RevealInnerValues,
}

use crate::commitment::CommitmentScheme;
#[cfg(test)]
use mockall::automock;

pub mod setup;

#[cfg_attr(test, automock)]
pub trait ProtocolConnection<CS: CommitmentScheme> {
    fn recv_public_parameters(&self) -> CS::PublicParameters;
    fn recv_commitment(&self) -> CS::Commitment;
    fn recv_commitments(&self) -> Vec<CS::Commitment>;

    fn send_public_parameters(&self, parameters: &CS::PublicParameters);
    fn send_commitment(&self, commitment: &CS::Commitment);
    fn send_commitments(&self, commitment: &[CS::Commitment]);
}

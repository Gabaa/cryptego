use crate::commitment::CommitmentScheme;
use crate::protocol::poscv::VerifierChoice;

#[cfg_attr(test, mockall::automock(type Error = std::convert::Infallible;))]
pub trait ProtocolConnection<CS: CommitmentScheme> {
    type Error: std::error::Error;

    fn recv_public_parameters(&mut self) -> Result<CS::PublicParameters, Self::Error>;
    fn recv_commitments(&mut self) -> Result<Vec<CS::Commitment>, Self::Error>;
    fn recv_choice(&mut self) -> Result<VerifierChoice, Self::Error>;
    fn recv_openings(&mut self) -> Result<(Vec<CS::Value>, Vec<CS::Randomness>), Self::Error>;
    fn recv_permutation(&mut self) -> Result<Vec<usize>, Self::Error>;
    fn recv_randomness(&mut self) -> Result<Vec<CS::Randomness>, Self::Error>;

    fn send_public_parameters(
        &mut self,
        parameters: &CS::PublicParameters,
    ) -> Result<(), Self::Error>;
    fn send_commitments(&mut self, commitments: &[CS::Commitment]) -> Result<(), Self::Error>;
    fn send_choice(&mut self, choice: VerifierChoice) -> Result<(), Self::Error>;
    fn send_openings(
        &mut self,
        values: &[CS::Value],
        randomness: &[CS::Randomness],
    ) -> Result<(), Self::Error>;
    fn send_permutation(&mut self, permutation: &[usize]) -> Result<(), Self::Error>;
    fn send_randomness(&mut self, randomness: &[CS::Randomness]) -> Result<(), Self::Error>;
}

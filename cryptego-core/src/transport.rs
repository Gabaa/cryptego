use std::sync::Arc;

use cryptego_commit::CommitmentScheme;
use serde::{Deserialize, Serialize};

use crate::{model::Position, protocol::poscv::VerifierChoice};

pub trait Transport<CS: CommitmentScheme> {
    fn recv(&mut self) -> Result<Message<CS>, TransportRecvError>;
    // TODO: make this an impl Into<Message<CS>> if possible
    fn send(&mut self, message: Message<CS>) -> Result<(), TransportSendError>;
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Message<CS: CommitmentScheme> {
    PublicParameters(CS::PublicParameters),
    Move(Position, Position),
    Opening(CS::Value, CS::Randomness),
    Openings(Vec<CS::Value>, Vec<CS::Randomness>),
    Commitments(Vec<CS::Commitment>),
    Randomness(Vec<CS::Randomness>),
    VerifierChoice(VerifierChoice),
    Permutation(Vec<usize>),
}

#[derive(Debug, thiserror::Error)]
pub enum TransportRecvError {
    #[error("no message available")]
    NoMessage,
    #[error("io error: {0}")]
    IoError(#[from] std::io::Error),
    #[error("deserialization error: {0}")]
    DeserializeFailed(#[source] Arc<dyn std::error::Error + Send + Sync>),
}

#[derive(Debug, thiserror::Error)]
pub enum TransportSendError {
    #[error("serialization error: {0}")]
    SerializeFailed(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("failed to send: {0}")]
    FailedToSend(#[source] Box<dyn std::error::Error + Send + Sync>),
}

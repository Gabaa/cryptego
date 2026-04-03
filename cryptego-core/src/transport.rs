use std::{borrow::Cow, sync::Arc};

use cryptego_commit::CommitmentScheme;
use serde::{Deserialize, Serialize};

use crate::{model::Position, protocol::poscv::VerifierChoice};

pub trait Transport<CS: CommitmentScheme> {
    fn recv(&mut self) -> Result<Message<'_, CS>, TransportRecvError>;
    // TODO: make this an impl Into<Message<CS>> if possible
    fn send(&mut self, message: Message<CS>) -> Result<(), TransportSendError>;
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Message<'a, CS: CommitmentScheme> {
    PublicParameters(Cow<'a, CS::PublicParameters>),
    Move(Cow<'a, (Position, Position)>),
    Opening(Cow<'a, (CS::Value, CS::Randomness)>),
    Openings(Cow<'a, (Vec<CS::Value>, Vec<CS::Randomness>)>),
    Commitments(Cow<'a, Vec<CS::Commitment>>),
    Randomness(Cow<'a, Vec<CS::Randomness>>),
    VerifierChoice(Cow<'a, VerifierChoice>),
    Permutation(Cow<'a, Vec<usize>>),
}

impl<CS: CommitmentScheme> Message<'_, CS> {
    pub fn from_public_parameters(pp: &CS::PublicParameters) -> Message<'_, CS> {
        Message::PublicParameters(Cow::Borrowed(pp))
    }

    pub fn from_move(mov: &(Position, Position)) -> Message<'_, CS> {
        Message::Move(Cow::Borrowed(mov))
    }

    pub fn from_opening(opening: &(CS::Value, CS::Randomness)) -> Message<'_, CS> {
        Message::Opening(Cow::Borrowed(opening))
    }

    pub fn from_openings(openings: &(Vec<CS::Value>, Vec<CS::Randomness>)) -> Message<'_, CS> {
        Message::Openings(Cow::Borrowed(openings))
    }

    pub fn from_commitments(commitments: &Vec<CS::Commitment>) -> Message<'_, CS> {
        Message::Commitments(Cow::Borrowed(commitments))
    }

    pub fn from_randomness(randomness: &Vec<CS::Randomness>) -> Message<'_, CS> {
        Message::Randomness(Cow::Borrowed(randomness))
    }

    pub fn from_verifier_choice(choice: &VerifierChoice) -> Message<'_, CS> {
        Message::VerifierChoice(Cow::Borrowed(choice))
    }

    pub fn from_permutation(permutation: &Vec<usize>) -> Message<'_, CS> {
        Message::Permutation(Cow::Borrowed(permutation))
    }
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

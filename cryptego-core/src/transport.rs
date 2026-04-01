use std::borrow::Cow;

use cryptego_commit::CommitmentScheme;
use serde::{Deserialize, Serialize};

use crate::{model::Position, protocol::poscv::VerifierChoice};

pub trait Transport<CS: CommitmentScheme> {
    type Error: std::error::Error;

    // TODO: Need to know whether a message was present or not. Either use `Result<Option<...>>` or
    //  define the returned error in this crate.
    fn recv(&mut self) -> Result<Message<'_, CS>, Self::Error>;
    // TODO: make this an impl Into<Message<CS>> if possible
    fn send(&mut self, message: Message<CS>) -> Result<(), Self::Error>;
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

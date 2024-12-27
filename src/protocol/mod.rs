use crate::commitment::{AdditiveCommitmentScheme, CommitmentScheme};
use crate::model::Rank;

pub mod play;
pub mod poscv;
pub mod setup;

pub type Position = (usize, usize);

#[derive(Debug, Clone, Copy)]
pub struct KnownCommitment<CS: CommitmentScheme> {
    value: CS::Value,
    randomness: CS::Randomness,
    commitment: CS::Commitment,
}

impl<CS: AdditiveCommitmentScheme> KnownCommitment<CS> {
    pub fn value(&self) -> &CS::Value {
        &self.value
    }

    pub fn randomness(&self) -> &CS::Randomness {
        &self.randomness
    }

    pub fn commitment(&self) -> &CS::Commitment {
        &self.commitment
    }

    fn add(&self, rhs: &KnownCommitment<CS>, pp: &CS::PublicParameters) -> KnownCommitment<CS> {
        KnownCommitment {
            value: CS::add_values(pp, &self.value, &rhs.value),
            randomness: CS::add_randomness(pp, &self.randomness, &rhs.randomness),
            commitment: CS::add_commitments(pp, &self.commitment, &rhs.commitment),
        }
    }
}

#[derive(Debug)]
pub enum Piece<CS: CommitmentScheme> {
    Friendly {
        rank: Rank,
        move_com: KnownCommitment<CS>,
        rank_com: KnownCommitment<CS>,
    },
    Enemy {
        move_com: CS::Commitment,
        rank_com: CS::Commitment,
    },
}

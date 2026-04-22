pub mod pedersen;

use std::{fmt::Debug, hash::Hash, iter::zip, ops::Add};

use serde::{Serialize, de::DeserializeOwned};

pub trait CommitmentScheme: Debug + Default + Send + Sync + 'static {
    type Randomness: Clone + Debug + Serialize + DeserializeOwned + Send + Sync;
    type Commitment: Clone + Debug + PartialEq + Serialize + DeserializeOwned + Send + Sync;
    type Value: Clone
        + Debug
        + PartialEq
        + Eq
        + Hash
        + From<u32>
        + From<bool>
        + TryInto<u32>
        + TryInto<bool>
        + Add<Output = Self::Value>
        + Serialize
        + DeserializeOwned
        + Send
        + Sync;
    type PublicParameters: Clone + Debug + Serialize + DeserializeOwned + Send + Sync;

    fn generate_public_parameters(security_parameter: usize) -> Self::PublicParameters;
    fn check_public_parameters(pp: &Self::PublicParameters) -> bool;
    fn commit_with_randomness(
        pp: &Self::PublicParameters,
        value: &Self::Value,
        randomness: &Self::Randomness,
    ) -> Self::Commitment;
    fn commit(
        pp: &Self::PublicParameters,
        value: &Self::Value,
    ) -> (Self::Commitment, Self::Randomness);

    fn open(
        pp: &Self::PublicParameters,
        value: &Self::Value,
        randomness: &Self::Randomness,
        commitment: &Self::Commitment,
    ) -> bool {
        *commitment == Self::commit_with_randomness(pp, value, randomness)
    }
}

pub trait AdditiveCommitmentScheme: CommitmentScheme {
    fn add_values(pp: &Self::PublicParameters, v1: &Self::Value, v2: &Self::Value) -> Self::Value;

    fn add_randomness(
        pp: &Self::PublicParameters,
        r1: &Self::Randomness,
        r2: &Self::Randomness,
    ) -> Self::Randomness;

    fn add_commitments(
        pp: &Self::PublicParameters,
        c: &Self::Commitment,
        d: &Self::Commitment,
    ) -> Self::Commitment;

    fn add_all_commitments(
        pp: &Self::PublicParameters,
        cs: &[Self::Commitment],
        ds: &[Self::Commitment],
    ) -> Vec<Self::Commitment> {
        assert_eq!(cs.len(), ds.len());
        zip(cs, ds)
            .map(|(c, d)| Self::add_commitments(pp, c, d))
            .collect()
    }
}

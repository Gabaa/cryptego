//! # Proof of Shuffled Commitment Values

use crate::{
    commitment::AdditiveCommitmentScheme, conn::ProtocolConnection, model::KnownCommitment,
    protocol::setup::SetupError,
};
use rand::prelude::{thread_rng, SliceRandom};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, iter::zip};

pub const PROOF_ITERATION_COUNT: usize = 20;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum VerifierChoice {
    RevealPermutationAndBlinding,
    RevealInnerValues,
}

pub struct ProofInput<'a, CS: AdditiveCommitmentScheme> {
    pp: &'a CS::PublicParameters,
    values: Vec<&'a CS::Value>,
    random_values: Vec<&'a CS::Randomness>,
    commitments: Vec<&'a CS::Commitment>,
}

impl<'a, CS: AdditiveCommitmentScheme> ProofInput<'a, CS> {
    pub fn new(pp: &'a CS::PublicParameters, known_commitments: &'a [KnownCommitment<CS>]) -> Self {
        let values = known_commitments.iter().map(|kc| kc.value()).collect();
        let random_values = known_commitments.iter().map(|kc| kc.randomness()).collect();
        let commitments = known_commitments.iter().map(|kc| kc.commitment()).collect();

        ProofInput {
            pp,
            values,
            random_values,
            commitments,
        }
    }
}

pub fn prove_shuffled_commitment_values<CS: AdditiveCommitmentScheme>(
    conn: &mut impl ProtocolConnection<CS>,
    proof_input: ProofInput<CS>,
) {
    let ProofInput {
        pp,
        values,
        random_values,
        commitments,
    } = proof_input;

    for _ in 0..PROOF_ITERATION_COUNT {
        let permutation = make_permutation::<40>();
        let (blinding_commitments, blinding_random_values): (
            Vec<CS::Commitment>,
            Vec<CS::Randomness>,
        ) = (0..40)
            .map(|_| CS::commit(pp, &CS::Value::from(false)))
            .collect();
        let blinded_commitments: Vec<CS::Commitment> = zip(&commitments, &blinding_commitments)
            .map(|(&c, b)| CS::add_commitments(pp, c, b))
            .collect();
        let blinded_shuffled_commitments = permute(&blinded_commitments, &permutation);

        conn.send_commitments(&blinded_shuffled_commitments)
            .unwrap();
        let choice = conn.recv_choice().unwrap();

        match choice {
            VerifierChoice::RevealPermutationAndBlinding => {
                conn.send_permutation(&permutation).unwrap();
                conn.send_randomness(&blinding_random_values).unwrap();
            }
            VerifierChoice::RevealInnerValues => {
                let values: Vec<CS::Value> = values.iter().map(|&v| v.clone()).collect();
                let shuffled_values = permute(&values, &permutation);
                let added_random_values: Vec<CS::Randomness> =
                    zip(&random_values, &blinding_random_values)
                        .map(|(r1, r2)| CS::add_randomness(proof_input.pp, r1, r2))
                        .collect();
                let shuffled_added_random_values = permute(&added_random_values, &permutation);

                conn.send_openings(&shuffled_values, &shuffled_added_random_values)
                    .unwrap();
            }
        }
    }
}

pub struct VerifyInfo<'a, CS: AdditiveCommitmentScheme> {
    pp: &'a CS::PublicParameters,
    commitments: Vec<&'a CS::Commitment>,
    expected_value_counts: HashMap<CS::Value, usize>,
}

impl<'a, CS: AdditiveCommitmentScheme> VerifyInfo<'a, CS> {
    pub fn new(
        pp: &'a CS::PublicParameters,
        commitments: Vec<&'a CS::Commitment>,
        expected_value_counts: HashMap<CS::Value, usize>,
    ) -> Self {
        VerifyInfo {
            pp,
            commitments,
            expected_value_counts,
        }
    }
}

pub fn verify_shuffled_commitment_values<CS: AdditiveCommitmentScheme>(
    conn: &mut impl ProtocolConnection<CS>,
    verify_info: VerifyInfo<CS>,
) -> Result<(), SetupError> {
    let VerifyInfo {
        pp,
        commitments,
        expected_value_counts,
    } = verify_info;

    for _ in 0..PROOF_ITERATION_COUNT {
        let blinded_shuffled_commitments = conn.recv_commitments().unwrap();

        let choice = random_choice();
        conn.send_choice(choice).unwrap();

        match choice {
            VerifierChoice::RevealPermutationAndBlinding => {
                let permutation = conn.recv_permutation().unwrap();
                validate_permutation(&permutation)?;
                let blinding_random_values = conn.recv_randomness().unwrap();

                let zero = CS::Value::from(false);

                for i in 0..40 {
                    let blinding_random_value = blinding_random_values
                        .get(i)
                        .expect("should have 40 values");

                    let blinding_commitment =
                        CS::commit_with_randomness(pp, &zero, blinding_random_value);
                    let commitment = *commitments.get(i).expect("should have 40 commitments");

                    let blinded_commitment =
                        CS::add_commitments(pp, commitment, &blinding_commitment);
                    let blinded_shuffled_commitment = blinded_shuffled_commitments
                        .get(*permutation.get(i).unwrap())
                        .unwrap();

                    if blinded_commitment != *blinded_shuffled_commitment {
                        return Err(SetupError::InvalidPermutationAndBlinding);
                    }
                }
            }
            VerifierChoice::RevealInnerValues => {
                let (shuffled_values, shuffled_randomness) = conn.recv_openings().unwrap();

                let mut counter = HashMap::new();

                for i in 0..40 {
                    let value = shuffled_values.get(i).expect("should have 40 values");
                    let random_value = shuffled_randomness
                        .get(i)
                        .expect("should have 40 random values");
                    let commitment = blinded_shuffled_commitments
                        .get(i)
                        .expect("should have 40 commitments");

                    if !CS::open(pp, value, random_value, commitment) {
                        return Err(SetupError::OpenFailed);
                    }

                    *counter.entry(value.clone()).or_insert(0) += 1;
                }

                // Check that counter has the expected number of values
                if counter.len() != expected_value_counts.len() {
                    return Err(SetupError::WrongNumberOfUniqueValues);
                }

                for (value, count) in counter {
                    let expected_count = *expected_value_counts
                        .get(&value)
                        .ok_or(SetupError::MissingExpectedValue)?;

                    if count != expected_count {
                        return Err(SetupError::UnexpectedNumberOfValues);
                    }
                }
            }
        }
    }

    Ok(())
}

fn make_permutation<const N: usize>() -> [usize; N] {
    let mut permutation: [usize; N] = (0..N).collect::<Vec<_>>().try_into().unwrap();
    permutation.shuffle(&mut thread_rng());
    permutation
}

fn permute<T: Clone>(values: &[T], permutation: &[usize]) -> Vec<T> {
    debug_assert_eq!(values.len(), permutation.len());

    let mut reverse_permutation = vec![0; permutation.len()];
    for i in 0..permutation.len() {
        reverse_permutation[permutation[i]] = i;
    }

    let mut permuted = Vec::with_capacity(values.len());
    for i in 0..values.len() {
        permuted.push(values[reverse_permutation[i]].clone());
    }

    permuted
}

fn random_choice() -> VerifierChoice {
    *[
        VerifierChoice::RevealPermutationAndBlinding,
        VerifierChoice::RevealInnerValues,
    ]
    .choose(&mut thread_rng())
    .unwrap()
}

fn validate_permutation(permutation: &[usize]) -> Result<(), SetupError> {
    for i in 0..permutation.len() {
        if !permutation.contains(&i) {
            return Err(SetupError::InvalidPermutation);
        }
    }

    Ok(())
}

//! # Proof of Shuffled Commitment Values

use std::{collections::HashMap, iter::zip};

use cryptego_commit::AdditiveCommitmentScheme;
use rand::{
    prelude::{thread_rng, SliceRandom},
    random,
};
use serde::{Deserialize, Serialize};

use crate::{
    model::KnownCommitment,
    protocol::{setup::SetupError, Protocol},
    transport::{Message, Transport},
};

pub const PROOF_ITERATION_COUNT: usize = 20;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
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

impl<CS: AdditiveCommitmentScheme, T: Transport<CS>> Protocol<CS, T> {
    pub fn prove_shuffled_commitment_values(
        &mut self,
        proof_input: ProofInput<CS>,
    ) -> Result<(), SetupError<T::Error>> {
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

            self.transport
                .send(Message::from_commitments(&blinded_shuffled_commitments))?;
            let Message::VerifierChoice(choice) = self.transport.recv()? else {
                return Err(SetupError::WrongMessageReceived("expected verifier choice"));
            };

            match choice.into_owned() {
                VerifierChoice::RevealPermutationAndBlinding => {
                    self.transport
                        .send(Message::from_permutation(&permutation.to_vec()))?;
                    self.transport
                        .send(Message::from_randomness(&blinding_random_values))?;
                }
                VerifierChoice::RevealInnerValues => {
                    // TODO: too much cloning and allocation here!
                    let values: Vec<CS::Value> = values.iter().map(|&v| v.clone()).collect();
                    let shuffled_values = permute(&values, &permutation);
                    let added_random_values: Vec<CS::Randomness> =
                        zip(&random_values, &blinding_random_values)
                            .map(|(r1, r2)| CS::add_randomness(proof_input.pp, r1, r2))
                            .collect();
                    let shuffled_added_random_values = permute(&added_random_values, &permutation);

                    self.transport.send(Message::from_openings(&(
                        shuffled_values,
                        shuffled_added_random_values,
                    )))?;
                }
            }
        }

        Ok(())
    }

    pub fn verify_shuffled_commitment_values(
        &mut self,
        verify_info: VerifyInfo<CS>,
    ) -> Result<(), SetupError<T::Error>> {
        let VerifyInfo {
            pp,
            commitments,
            expected_value_counts,
        } = verify_info;

        for _ in 0..PROOF_ITERATION_COUNT {
            let Message::Commitments(blinded_shuffled_commitments) = self.transport.recv()? else {
                return Err(SetupError::WrongMessageReceived("expected commitments"));
            };
            let blinded_shuffled_commitments = blinded_shuffled_commitments.into_owned();

            let choice = random_choice();
            self.transport
                .send(Message::from_verifier_choice(&choice))?;

            match choice {
                VerifierChoice::RevealPermutationAndBlinding => {
                    let Message::Permutation(permutation) = self.transport.recv()? else {
                        return Err(SetupError::WrongMessageReceived("expected permutation"));
                    };
                    let permutation = permutation.into_owned();
                    validate_permutation(&permutation)?;
                    let Message::Randomness(blinding_random_values) = self.transport.recv()? else {
                        return Err(SetupError::WrongMessageReceived("expected randomness"));
                    };

                    let zero = CS::Value::from(false);

                    for i in 0..40 {
                        let blinding_random_value = &blinding_random_values[i];

                        let blinding_commitment =
                            CS::commit_with_randomness(pp, &zero, blinding_random_value);
                        let commitment = &commitments[i];

                        let blinded_commitment =
                            CS::add_commitments(pp, commitment, &blinding_commitment);
                        let blinded_shuffled_commitment =
                            &blinded_shuffled_commitments[permutation[i]];

                        if blinded_commitment != *blinded_shuffled_commitment {
                            return Err(SetupError::InvalidPermutationAndBlinding);
                        }
                    }
                }
                VerifierChoice::RevealInnerValues => {
                    let Message::Openings(shuffled_values) = self.transport.recv()? else {
                        return Err(SetupError::WrongMessageReceived("expected openings"));
                    };
                    let (shuffled_values, shuffled_randomness) = shuffled_values.into_owned();

                    let mut counter = HashMap::new();

                    for i in 0..40 {
                        let value = &shuffled_values[i];
                        let random_value = &shuffled_randomness[i];
                        let commitment = &blinded_shuffled_commitments[i];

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
}

fn make_permutation<const N: usize>() -> [usize; N] {
    let mut permutation: [usize; N] = match (0..N).collect::<Vec<_>>().try_into() {
        Ok(permutation) => permutation,
        Err(_) => unreachable!(),
    };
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
    if random() {
        VerifierChoice::RevealPermutationAndBlinding
    } else {
        VerifierChoice::RevealInnerValues
    }
}

fn validate_permutation<E: std::error::Error>(permutation: &[usize]) -> Result<(), SetupError<E>> {
    for i in 0..permutation.len() {
        if !permutation.contains(&i) {
            return Err(SetupError::InvalidPermutation);
        }
    }

    Ok(())
}

mod common;

use std::{error::Error, iter::repeat_with};

use cryptego_core::{
    commit::{
        pedersen::{Commitment, ParameterSet, PedersenCommitment, Randomness, Value},
        AdditiveCommitmentScheme, CommitmentScheme,
    },
    protocol::{
        poscv::VerifierChoice::{RevealInnerValues, RevealPermutationAndBlinding},
        setup::SetupError,
        Protocol,
    },
    transport::{Message, Transport},
};
use rand::{prelude::SliceRandom, thread_rng};

use crate::common::{connection::LocalProtocolConnection, DEFAULT_PIECE_SETUP};

#[tokio::test]
async fn cannot_fake_proof_when_preparing_for_revealing_inner_values_only(
) -> Result<(), Box<dyn Error>> {
    let (conn1, conn2) = LocalProtocolConnection::new_pair();

    let handle: tokio::task::JoinHandle<Result<(), SetupError>> = tokio::spawn(async {
        let mut conn = conn2;

        let Message::<PedersenCommitment>::PublicParameters(pp) = conn.recv().await? else {
            panic!("expected public parameters")
        };

        // Send actual commitments
        let (crs, _) = fake_commitments(&pp);
        conn.send(Message::<PedersenCommitment>::Commitments(crs))
            .await?;
        let (cms, _) = fake_commitments(&pp);
        conn.send(Message::<PedersenCommitment>::Commitments(cms))
            .await?;

        // Perform the proof iterations
        for _ in 0..20 {
            // Preparing for the "RevealInnerValues" case
            let faked_values = DEFAULT_PIECE_SETUP
                .iter()
                .map(|r| Value::from(*r as isize as u32))
                .collect::<Vec<_>>();

            let (faked_commitments, randomness) = faked_values
                .iter()
                .map(|v| PedersenCommitment::commit(&pp, v))
                .collect::<(Vec<_>, Vec<_>)>();
            conn.send(Message::<PedersenCommitment>::Commitments(
                faked_commitments,
            ))
            .await?;

            let Message::<PedersenCommitment>::VerifierChoice(choice) = conn.recv().await? else {
                panic!("expected choice");
            };

            match choice {
                RevealPermutationAndBlinding => {
                    // oh no. just do something.
                    conn.send(Message::<PedersenCommitment>::Permutation(
                        (0..40).collect::<Vec<_>>(),
                    ))
                    .await?;
                    conn.send(Message::<PedersenCommitment>::Randomness(randomness))
                        .await?;
                }
                RevealInnerValues => {
                    // this is what we prepared for!
                    conn.send(Message::<PedersenCommitment>::Openings(
                        faked_values,
                        randomness,
                    ))
                    .await?;
                }
            }
        }

        panic!("we really shouldn't get here without setup failing!")
    });

    let result = Protocol::<PedersenCommitment, _>::new(conn1)
        .setup(false, &DEFAULT_PIECE_SETUP)
        .await;
    eprintln!("Result (with cheating enemy): {:?}", result);
    assert!(matches!(
        result,
        Err(SetupError::InvalidPermutationAndBlinding)
    ));

    assert!(matches!(handle.await, Ok(Err(..))));

    Ok(())
}

#[tokio::test]
async fn cannot_fake_proof_when_preparing_for_revealing_permutation_and_blinding_only() {
    let (conn1, conn2) = LocalProtocolConnection::new_pair();

    let handle: tokio::task::JoinHandle<Result<(), SetupError>> = tokio::spawn(async {
        let mut conn = conn2;

        let Message::<PedersenCommitment>::PublicParameters(pp) = conn.recv().await? else {
            panic!("expected public parameters")
        };

        // Send actual commitments
        let (crs, _) = fake_commitments(&pp);
        conn.send(Message::<PedersenCommitment>::Commitments(crs.clone()))
            .await?;
        let (cms, _) = fake_commitments(&pp);
        conn.send(Message::<PedersenCommitment>::Commitments(cms.clone()))
            .await?;

        // Perform the proof iterations
        for _ in 0..20 {
            // Preparing for the "RevealPermutationAndBlinding" case
            let mut permutation = (0..40).collect::<Vec<_>>();
            permutation.shuffle(&mut thread_rng());

            let (blinding_commitments, blinding_randomness) = (0..40)
                .map(|_| PedersenCommitment::commit(&pp, &Value::from(0)))
                .collect::<(Vec<_>, Vec<_>)>();
            let added_commitments =
                PedersenCommitment::add_all_commitments(&pp, &crs, &blinding_commitments);

            conn.send(Message::<PedersenCommitment>::Commitments(
                added_commitments,
            ))
            .await?;

            let Message::<PedersenCommitment>::VerifierChoice(choice) = conn.recv().await? else {
                panic!("expected choice");
            };

            match choice {
                RevealPermutationAndBlinding => {
                    // this is what we prepared for!
                    conn.send(Message::<PedersenCommitment>::Permutation(
                        (0..40).collect::<Vec<_>>(),
                    ))
                    .await?;
                    conn.send(Message::<PedersenCommitment>::Randomness(
                        blinding_randomness,
                    ))
                    .await?;
                }
                RevealInnerValues => {
                    // oh no. just do something.
                    let faked_values = DEFAULT_PIECE_SETUP
                        .iter()
                        .map(|r| Value::from(*r as isize as u32))
                        .collect::<Vec<_>>();
                    conn.send(Message::<PedersenCommitment>::Openings(
                        faked_values,
                        blinding_randomness,
                    ))
                    .await?;
                }
            }
        }

        panic!("we really shouldn't get here without setup failing!");
    });

    let result = Protocol::<PedersenCommitment, _>::new(conn1)
        .setup(false, &DEFAULT_PIECE_SETUP)
        .await;
    eprintln!("Result (with cheating enemy): {:?}", result);
    assert!(matches!(result, Err(SetupError::OpenFailed)));

    assert!(matches!(handle.await, Ok(Err(_))));
}

fn fake_commitments(pp: &ParameterSet) -> (Vec<Commitment>, Vec<Randomness>) {
    repeat_with(|| PedersenCommitment::commit(pp, &Value::from(0u32)))
        .take(40)
        .collect()
}

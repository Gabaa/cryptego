mod common;

use std::{error::Error, iter::repeat_with, thread::JoinHandle};

use cryptego_commit::{
    pedersen::{Commitment, ParameterSet, PedersenCommitment, Randomness, Value},
    AdditiveCommitmentScheme, CommitmentScheme,
};
use cryptego_core::{
    transport::Transport,
    protocol::{
        poscv::VerifierChoice::{RevealInnerValues, RevealPermutationAndBlinding},
        setup::SetupError,
        Protocol,
    },
};
use rand::{prelude::SliceRandom, thread_rng};

use crate::common::{
    connection::{LocalProtocolConnection, LocalProtocolConnectionError},
    DEFAULT_PIECE_SETUP,
};

#[test]
fn cannot_fake_proof_when_preparing_for_revealing_inner_values_only() -> Result<(), Box<dyn Error>>
{
    let (conn1, conn2) = LocalProtocolConnection::new_pair();

    let handle: JoinHandle<Result<(), LocalProtocolConnectionError>> =
        std::thread::spawn(move || {
            let mut conn = conn2;

            let pp = conn.recv::<ParameterSet>()?;

            // Send actual commitments
            let (crs, _) = fake_commitments(&pp);
            conn.send::<Vec<_>>(&crs)?;
            let (cms, _) = fake_commitments(&pp);
            conn.send::<Vec<_>>(&cms)?;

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
                conn.send::<Vec<_>>(&faked_commitments)?;

                match conn.recv()? {
                    RevealPermutationAndBlinding => {
                        // oh no. just do something.
                        conn.send(&(0..40).collect::<Vec<_>>())?;
                        conn.send(&randomness)?;
                    }
                    RevealInnerValues => {
                        // this is what we prepared for!
                        conn.send(&(faked_values, randomness))?;
                    }
                }
            }

            panic!("we really shouldn't get here without setup failing!")
        });

    let result = Protocol::<PedersenCommitment, _>::new(conn1).setup(false, &DEFAULT_PIECE_SETUP);
    eprintln!("Result (with cheating enemy): {:?}", result);
    assert!(matches!(
        result,
        Err(SetupError::InvalidPermutationAndBlinding)
    ));

    assert!(matches!(handle.join(), Ok(Err(..))));

    Ok(())
}

#[test]
fn cannot_fake_proof_when_preparing_for_revealing_permutation_and_blinding_only() {
    let (conn1, conn2) = LocalProtocolConnection::new_pair();

    let handle: JoinHandle<Result<(), LocalProtocolConnectionError>> =
        std::thread::spawn(move || {
            let mut conn = conn2;

            let pp = conn.recv::<ParameterSet>()?;

            // Send actual commitments
            let (crs, _) = fake_commitments(&pp);
            conn.send::<Vec<_>>(&crs)?;
            let (cms, _) = fake_commitments(&pp);
            conn.send::<Vec<_>>(&cms)?;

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

                conn.send::<Vec<_>>(&added_commitments)?;

                match conn.recv()? {
                    RevealPermutationAndBlinding => {
                        // this is what we prepared for!
                        conn.send(&(0..40).collect::<Vec<_>>())?;
                        conn.send(&blinding_randomness)?;
                    }
                    RevealInnerValues => {
                        // oh no. just do something.
                        let faked_values = DEFAULT_PIECE_SETUP
                            .iter()
                            .map(|r| Value::from(*r as isize as u32))
                            .collect::<Vec<_>>();
                        conn.send(&(faked_values, blinding_randomness))?;
                    }
                }
            }

            panic!("we really shouldn't get here without setup failing!");
        });

    let result = Protocol::<PedersenCommitment, _>::new(conn1).setup(false, &DEFAULT_PIECE_SETUP);
    eprintln!("Result (with cheating enemy): {:?}", result);
    assert!(matches!(result, Err(SetupError::OpenFailed)));

    assert!(matches!(handle.join(), Ok(Err(_))));
}

fn fake_commitments(pp: &ParameterSet) -> (Vec<Commitment>, Vec<Randomness>) {
    repeat_with(|| PedersenCommitment::commit(pp, &Value::from(0u32)))
        .take(40)
        .collect()
}

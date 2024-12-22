mod common;

use crate::common::connection::LocalProtocolConnection;
use crate::common::DEFAULT_PIECE_SETUP;
use std::iter::repeat_with;
use stratego_p2p::commitment::pedersen::{
    Commitment, ParameterSet, PedersenCommitment, Randomness, Value,
};
use stratego_p2p::commitment::CommitmentScheme;
use stratego_p2p::conn::ProtocolConnection;
use stratego_p2p::protocol::poscv::VerifierChoice;
use stratego_p2p::protocol::poscv::VerifierChoice::RevealInnerValues;
use stratego_p2p::protocol::setup::{setup, SetupError};
use VerifierChoice::RevealPermutationAndBlinding;

/// Test that one party is not able to finish the PoSCV with new commitments.
#[test]
fn cannot_fake_proof() {
    let (conn1, conn2) = LocalProtocolConnection::<PedersenCommitment>::new_pair();

    let handle = std::thread::spawn(move || {
        let conn = conn2;

        let pp = conn.recv_public_parameters();

        // Send actual commitments
        let (crs, _) = fake_commitments(&pp);
        conn.send_commitments(&crs);
        let (cms, _) = fake_commitments(&pp);
        conn.send_commitments(&cms);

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
            conn.send_commitments(&faked_commitments);

            let choice = conn.recv_choice();
            match choice {
                RevealPermutationAndBlinding => {
                    // oh no. just do something.
                    conn.send_permutation(&(0..40).collect::<Vec<_>>());
                    conn.send_randomness(&randomness);
                }
                RevealInnerValues => {
                    // this is what we prepared for!
                    conn.send_openings(&faked_values, &randomness);
                }
            }
        }

        panic!("we really shouldn't get here without setup failing!");
    });

    let result = setup(&conn1, false, &DEFAULT_PIECE_SETUP);
    eprintln!("Result (with cheating enemy): {:?}", result);
    assert!(matches!(
        result,
        Err(SetupError::InvalidPermutationAndBlinding)
    ));

    assert!(matches!(handle.join(), Err(..)));
}

fn fake_commitments(pp: &ParameterSet) -> (Vec<Commitment>, Vec<Randomness>) {
    repeat_with(|| PedersenCommitment::commit(&pp, &Value::from(0u32)))
        .take(40)
        .collect()
}

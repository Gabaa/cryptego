mod common;

use crate::common::DEFAULT_PIECE_SETUP;
use std::iter::{repeat_with, zip};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;
use stratego_p2p::commitment::pedersen::PedersenCommitment;
use stratego_p2p::commitment::AdditiveCommitmentScheme;
use stratego_p2p::protocol::{ProtocolConnection, VerifierChoice};
use stratego_p2p::state::setup::SetupState;

#[test]
fn setup_works() {
    let (conn1, conn2) = LocalProtocolConnection::<PedersenCommitment>::new_pair();

    let handle1 = std::thread::spawn(move || {
        let mut state = SetupState::<PedersenCommitment>::new(true);

        for x in 0..10 {
            for y in 0..4 {
                state
                    .add_piece((x, y), DEFAULT_PIECE_SETUP[x * 4 + y])
                    .expect("Could not add piece");
            }
        }

        assert!(state.setup(&conn1).is_ok());
    });

    let handle2 = std::thread::spawn(move || {
        let mut state = SetupState::<PedersenCommitment>::new(false);

        for x in 0..10 {
            for y in 0..4 {
                state
                    .add_piece((9 - x, 9 - y), DEFAULT_PIECE_SETUP[x * 4 + y])
                    .expect("Could not add piece");
            }
        }

        assert!(state.setup(&conn2).is_ok());
    });

    handle1.join().unwrap();
    handle2.join().unwrap();
}

struct LocalProtocolConnection<CS: AdditiveCommitmentScheme> {
    name: String,

    tx_pp: Sender<CS::PublicParameters>,
    rx_pp: Receiver<CS::PublicParameters>,

    tx_cm: Sender<CS::Commitment>,
    rx_cm: Receiver<CS::Commitment>,

    tx_choice: Sender<VerifierChoice>,
    rx_choice: Receiver<VerifierChoice>,

    tx_perm: Sender<Vec<usize>>,
    rx_perm: Receiver<Vec<usize>>,

    tx_open: Sender<(CS::Value, CS::Randomness)>,
    rx_open: Receiver<(CS::Value, CS::Randomness)>,
}

impl<CS: AdditiveCommitmentScheme> LocalProtocolConnection<CS> {
    fn new_pair() -> (Self, Self) {
        // Sending/receiving public parameters
        let (tx_pp1, rx_pp1) = channel::<CS::PublicParameters>();
        let (tx_pp2, rx_pp2) = channel::<CS::PublicParameters>();

        // Sending/receiving commitments
        let (tx_cm1, rx_cm1) = channel::<CS::Commitment>();
        let (tx_cm2, rx_cm2) = channel::<CS::Commitment>();

        // Sending/receiving choices
        let (tx_choice1, rx_choice1) = channel::<VerifierChoice>();
        let (tx_choice2, rx_choice2) = channel::<VerifierChoice>();

        // Sending/receiving permutations
        let (tx_perm1, rx_perm1) = channel::<Vec<usize>>();
        let (tx_perm2, rx_perm2) = channel::<Vec<usize>>();

        // Sending/receiving openings
        let (tx_open1, rx_open1) = channel::<(CS::Value, CS::Randomness)>();
        let (tx_open2, rx_open2) = channel::<(CS::Value, CS::Randomness)>();

        (
            LocalProtocolConnection {
                name: String::from("Player 1"),
                tx_pp: tx_pp1,
                rx_pp: rx_pp2,
                tx_cm: tx_cm1,
                rx_cm: rx_cm2,
                tx_choice: tx_choice1,
                rx_choice: rx_choice2,
                tx_perm: tx_perm1,
                rx_perm: rx_perm2,
                tx_open: tx_open1,
                rx_open: rx_open2,
            },
            LocalProtocolConnection {
                name: String::from("Player 2"),
                tx_pp: tx_pp2,
                rx_pp: rx_pp1,
                tx_cm: tx_cm2,
                rx_cm: rx_cm1,
                tx_choice: tx_choice2,
                rx_choice: rx_choice1,
                tx_perm: tx_perm2,
                rx_perm: rx_perm1,
                tx_open: tx_open2,
                rx_open: rx_open1,
            },
        )
    }
}

impl<CS: AdditiveCommitmentScheme> ProtocolConnection<CS> for LocalProtocolConnection<CS> {
    fn recv_public_parameters(&self) -> CS::PublicParameters {
        eprintln!("{} receiving public parameters", self.name);
        self.rx_pp
            .recv_timeout(Duration::from_millis(5000))
            .unwrap()
    }

    fn recv_commitment(&self) -> CS::Commitment {
        self.rx_cm
            .recv_timeout(Duration::from_millis(5000))
            .unwrap()
    }

    fn recv_commitments(&self) -> Vec<CS::Commitment> {
        eprintln!("{} receiving commitments", self.name);
        repeat_with(|| self.recv_commitment()).take(40).collect()
    }

    fn recv_choice(&self) -> VerifierChoice {
        eprintln!("{} receiving choice", self.name);
        self.rx_choice
            .recv_timeout(Duration::from_millis(5000))
            .unwrap()
    }

    fn recv_opening(&self) -> (CS::Value, CS::Randomness) {
        self.rx_open
            .recv_timeout(Duration::from_millis(5000))
            .unwrap()
    }

    fn recv_openings(&self) -> (Vec<CS::Value>, Vec<CS::Randomness>) {
        eprintln!("{} receiving openings", self.name);
        repeat_with(|| self.recv_opening()).take(40).collect()
    }

    fn recv_permutation(&self) -> Vec<usize> {
        eprintln!("{} receiving permutation", self.name);
        self.rx_perm
            .recv_timeout(Duration::from_millis(5000))
            .unwrap()
    }

    fn send_public_parameters(&self, parameters: &CS::PublicParameters) {
        eprintln!("{} sending public parameters", self.name);
        self.tx_pp.send(parameters.clone()).unwrap();
    }

    fn send_commitment(&self, commitment: &CS::Commitment) {
        self.tx_cm.send(commitment.clone()).unwrap();
    }

    fn send_commitments(&self, commitments: &[CS::Commitment]) {
        eprintln!("{} sending commitments", self.name);
        for cm in commitments {
            self.send_commitment(cm)
        }
    }

    fn send_choice(&self, choice: VerifierChoice) {
        eprintln!("{} sending choice", self.name);
        self.tx_choice.send(choice).unwrap();
    }

    fn send_opening(&self, value: &CS::Value, randomness: &CS::Randomness) {
        self.tx_open
            .send((value.clone(), randomness.clone()))
            .unwrap();
    }

    fn send_openings(&self, values: &[CS::Value], randomness: &[CS::Randomness]) {
        eprintln!("{} sending openings", self.name);
        for (value, randomness) in zip(values, randomness) {
            self.send_opening(value, randomness)
        }
    }

    fn send_permutation(&self, permutation: &[usize]) {
        eprintln!("{} sending permutation", self.name);
        self.tx_perm
            .send(permutation.iter().copied().collect())
            .unwrap()
    }
}

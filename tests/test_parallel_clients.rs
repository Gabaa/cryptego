mod common;

use crate::common::DEFAULT_PIECE_SETUP;
use std::collections::HashSet;
use std::iter::{repeat_with, zip};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;
use stratego_p2p::commitment::pedersen::PedersenCommitment;
use stratego_p2p::commitment::AdditiveCommitmentScheme;
use stratego_p2p::conn::ProtocolConnection;
use stratego_p2p::protocol::poscv::VerifierChoice;
use stratego_p2p::protocol::setup::setup;
use stratego_p2p::protocol::{Piece, Position};

#[test]
fn setup_works() {
    let (conn1, conn2) = LocalProtocolConnection::<PedersenCommitment>::new_pair();

    let handle1 = std::thread::spawn(move || setup(&conn1, true, &DEFAULT_PIECE_SETUP));
    let handle2 = std::thread::spawn(move || setup(&conn2, false, &DEFAULT_PIECE_SETUP));

    let res1 = handle1.join();
    let res2 = handle2.join();
    eprintln!("Thread 1 result: {:?}", res1);
    eprintln!("Thread 2 result: {:?}", res2);

    if let (Ok(Ok(setup1)), Ok(Ok(setup2))) = (&res1, &res2) {
        let pieces1 = &setup1.piece_map;
        let pieces2 = &setup2.piece_map;

        let positions1: HashSet<Position> = pieces1.keys().cloned().collect();
        let positions2: HashSet<Position> = pieces2.keys().cloned().collect();
        assert_eq!(positions1, positions2);

        positions1
            .into_iter()
            .flat_map(|p| Some((pieces1.get(&p)?, pieces2.get(&p)?)))
            .for_each(check_pieces_match_across_clients);
    } else {
        panic!(
            "One or more setup procedures failed: {:?}, {:?}",
            res1, res2
        );
    }
}

fn check_pieces_match_across_clients(
    pieces: (&Piece<PedersenCommitment>, &Piece<PedersenCommitment>),
) {
    let piece1 = pieces.0;
    let piece2 = pieces.1;

    match (piece1, piece2) {
        (
            Piece::Friendly {
                move_com: cmf,
                rank_com: crf,
                ..
            },
            Piece::Enemy {
                move_com: cme,
                rank_com: cre,
            },
        )
        | (
            Piece::Enemy {
                move_com: cme,
                rank_com: cre,
            },
            Piece::Friendly {
                move_com: cmf,
                rank_com: crf,
                ..
            },
        ) => {
            assert_eq!(cmf.commitment(), cme);
            assert_eq!(crf.commitment(), cre);
        }
        _ => panic!("Pieces did not match: {:?}, {:?}", piece1, piece2),
    }
}

#[test]
fn two_starting_players_fail() {
    let (conn1, conn2) = LocalProtocolConnection::<PedersenCommitment>::new_pair();

    let handle1 = std::thread::spawn(move || setup(&conn1, true, &DEFAULT_PIECE_SETUP));
    let handle2 = std::thread::spawn(move || setup(&conn2, true, &DEFAULT_PIECE_SETUP));

    let res1 = handle1.join();
    let res2 = handle2.join();
    eprintln!("Thread 1 result: {:?}", res1);
    eprintln!("Thread 2 result: {:?}", res2);
    assert!(matches!(res1, Err(..))); // panic due to timeout
    assert!(matches!(res2, Err(..))); // panic due to timeout
}

#[test]
fn two_non_starting_players_fail() {
    let (conn1, conn2) = LocalProtocolConnection::<PedersenCommitment>::new_pair();

    let handle1 = std::thread::spawn(move || setup(&conn1, false, &DEFAULT_PIECE_SETUP));
    let handle2 = std::thread::spawn(move || setup(&conn2, false, &DEFAULT_PIECE_SETUP));

    let res1 = handle1.join();
    let res2 = handle2.join();
    eprintln!("Thread 1 result: {:?}", res1);
    eprintln!("Thread 2 result: {:?}", res2);
    assert!(matches!(res1, Err(..))); // panic due to timeout
    assert!(matches!(res2, Err(..))); // panic due to timeout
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

    tx_rand: Sender<CS::Randomness>,
    rx_rand: Receiver<CS::Randomness>,

    tx_val: Sender<CS::Value>,
    rx_val: Receiver<CS::Value>,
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

        // Sending/receiving randomness
        let (tx_rand1, rx_rand1) = channel::<CS::Randomness>();
        let (tx_rand2, rx_rand2) = channel::<CS::Randomness>();

        // Sending/receiving values
        let (tx_val1, rx_val1) = channel::<CS::Value>();
        let (tx_val2, rx_val2) = channel::<CS::Value>();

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
                tx_rand: tx_rand1,
                rx_rand: rx_rand2,
                tx_val: tx_val1,
                rx_val: rx_val2,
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
                tx_rand: tx_rand2,
                rx_rand: rx_rand1,
                tx_val: tx_val2,
                rx_val: rx_val1,
            },
        )
    }
}

const RECV_TIMEOUT: Duration = Duration::from_millis(3000);

impl<CS: AdditiveCommitmentScheme> ProtocolConnection<CS> for LocalProtocolConnection<CS> {
    fn recv_public_parameters(&self) -> CS::PublicParameters {
        eprintln!("{} receiving public parameters", self.name);
        self.rx_pp
            .recv_timeout(RECV_TIMEOUT)
            .expect("should receive public parameters")
    }

    fn recv_commitments(&self) -> Vec<CS::Commitment> {
        eprintln!("{} receiving commitments", self.name);
        repeat_with(|| {
            self.rx_cm
                .recv_timeout(RECV_TIMEOUT)
                .expect("should receive commitment")
        })
        .take(40)
        .collect()
    }

    fn recv_choice(&self) -> VerifierChoice {
        eprintln!("{} receiving choice", self.name);
        self.rx_choice
            .recv_timeout(RECV_TIMEOUT)
            .expect("should receive choice")
    }

    fn recv_openings(&self) -> (Vec<CS::Value>, Vec<CS::Randomness>) {
        eprintln!("{} receiving openings", self.name);
        repeat_with(|| {
            (
                self.rx_val
                    .recv_timeout(RECV_TIMEOUT)
                    .expect("should receive value (for opening)"),
                self.rx_rand
                    .recv_timeout(RECV_TIMEOUT)
                    .expect("should receive randomness (for opening)"),
            )
        })
        .take(40)
        .collect()
    }

    fn recv_permutation(&self) -> Vec<usize> {
        eprintln!("{} receiving permutation", self.name);
        self.rx_perm
            .recv_timeout(RECV_TIMEOUT)
            .expect("should receive permutation")
    }

    fn recv_randomness(&self) -> Vec<CS::Randomness> {
        repeat_with(|| {
            self.rx_rand
                .recv_timeout(RECV_TIMEOUT)
                .expect("should receive randomness")
        })
        .take(40)
        .collect()
    }

    fn send_public_parameters(&self, parameters: &CS::PublicParameters) {
        eprintln!("{} sending public parameters", self.name);
        self.tx_pp
            .send(parameters.clone())
            .expect("should send public parameters");
    }

    fn send_commitments(&self, commitments: &[CS::Commitment]) {
        eprintln!("{} sending commitments", self.name);
        for cm in commitments {
            self.tx_cm.send(cm.clone()).expect("should send commitment");
        }
    }

    fn send_choice(&self, choice: VerifierChoice) {
        eprintln!("{} sending choice", self.name);
        self.tx_choice.send(choice).expect("should send choice");
    }

    fn send_openings(&self, values: &[CS::Value], randomness: &[CS::Randomness]) {
        eprintln!("{} sending openings", self.name);
        for (value, randomness) in zip(values, randomness) {
            self.tx_val
                .send(value.clone())
                .expect("should send value (for opening)");
            self.tx_rand
                .send(randomness.clone())
                .expect("should send randomness (for opening)");
        }
    }

    fn send_permutation(&self, permutation: &[usize]) {
        eprintln!("{} sending permutation", self.name);
        self.tx_perm
            .send(permutation.to_vec())
            .expect("should send permutation");
    }

    fn send_randomness(&self, randomness: &[CS::Randomness]) {
        for rand in randomness {
            self.tx_rand
                .send(rand.clone())
                .expect("should send randomness");
        }
    }
}

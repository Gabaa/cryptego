mod common;

use crate::common::connection::LocalProtocolConnection;
use crate::common::DEFAULT_PIECE_SETUP;
use stratego_p2p::commitment::pedersen::PedersenCommitment;
use stratego_p2p::commitment::AdditiveCommitmentScheme;
use stratego_p2p::conn::ProtocolConnection;
use stratego_p2p::protocol::setup::{setup, SetupOutput};
use stratego_p2p::protocol::Piece;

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
        check_consistent_setup(setup1, setup2);
    } else {
        panic!(
            "One or more setup procedures failed: {:?}, {:?}",
            res1, res2
        );
    }
}

fn check_consistent_setup(
    setup1: &SetupOutput<PedersenCommitment>,
    setup2: &SetupOutput<PedersenCommitment>,
) {
    let pieces1 = &setup1.piece_map;
    let pieces2 = &setup2.piece_map;

    // Check that we have the correct number of pieces.
    assert_eq!(pieces1.len(), 80);
    assert_eq!(pieces2.len(), 80);

    // Check that pieces have correct types for both setups.
    for x in 0..10 {
        for y in 0..4 {
            let piece = pieces1.get(&(x, y));
            assert!(matches!(piece, Some(Piece::Friendly { .. })));
            let opposite_piece = pieces1.get(&(9 - x, 9 - y));
            assert!(matches!(opposite_piece, Some(Piece::Enemy { .. })));

            let piece = pieces2.get(&(x, y));
            assert!(matches!(piece, Some(Piece::Enemy { .. })));
            let opposite_piece = pieces2.get(&(9 - x, 9 - y));
            assert!(matches!(opposite_piece, Some(Piece::Friendly { .. })));
        }
    }

    // Check that the commitments stored in the pieces match across both clients.
    pieces1
        .keys()
        .cloned()
        .flat_map(|pos| Some((pieces1.get(&pos)?, pieces2.get(&pos)?)))
        .for_each(check_pieces_match_across_clients);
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

mod common;

use cryptego_commit::pedersen::PedersenCommitment;
use cryptego_core::{
    model::{EnemyPiece, FriendlyPiece, Piece},
    protocol::{
        setup::{SetupError, SetupOutput},
        Protocol,
    },
};

use crate::common::{
    connection::{LocalProtocolConnection, LocalProtocolConnectionError},
    DEFAULT_PIECE_SETUP,
};

#[test]
fn setup_works() {
    let (conn1, conn2) = LocalProtocolConnection::new_pair();

    let handle1 =
        std::thread::spawn(move || Protocol::new(conn1).setup(true, &DEFAULT_PIECE_SETUP));
    let handle2 =
        std::thread::spawn(move || Protocol::new(conn2).setup(false, &DEFAULT_PIECE_SETUP));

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
            let piece = pieces1.get(&(x, y).into());
            assert!(matches!(piece, Some(Piece::Friendly { .. })));
            let opposite_piece = pieces1.get(&(9 - x, 9 - y).into());
            assert!(matches!(opposite_piece, Some(Piece::Enemy { .. })));

            let piece = pieces2.get(&(x, y).into());
            assert!(matches!(piece, Some(Piece::Enemy { .. })));
            let opposite_piece = pieces2.get(&(9 - x, 9 - y).into());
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
            Piece::Friendly(FriendlyPiece {
                move_com: cmf,
                rank_com: crf,
                ..
            }),
            Piece::Enemy(EnemyPiece {
                move_com: cme,
                rank_com: cre,
            }),
        )
        | (
            Piece::Enemy(EnemyPiece {
                move_com: cme,
                rank_com: cre,
            }),
            Piece::Friendly(FriendlyPiece {
                move_com: cmf,
                rank_com: crf,
                ..
            }),
        ) => {
            assert_eq!(cmf.commitment(), cme);
            assert_eq!(crf.commitment(), cre);
        }
        _ => panic!("Pieces did not match: {:?}, {:?}", piece1, piece2),
    }
}

#[test]
fn two_starting_players_fail() {
    let (conn1, conn2) = LocalProtocolConnection::new_pair();

    let handle1 = std::thread::spawn(move || {
        Protocol::<PedersenCommitment, _>::new(conn1).setup(true, &DEFAULT_PIECE_SETUP)
    });
    let handle2 = std::thread::spawn(move || {
        Protocol::<PedersenCommitment, _>::new(conn2).setup(true, &DEFAULT_PIECE_SETUP)
    });

    let res1 = handle1.join();
    let res2 = handle2.join();
    eprintln!("Thread 1 result: {:?}", res1);
    eprintln!("Thread 2 result: {:?}", res2);
    assert!(matches!(
        res1,
        Ok(Err(SetupError::ConnectionFailure(
            LocalProtocolConnectionError::RecvTimeout(_)
        )))
    ));
    assert!(matches!(
        res2,
        Ok(Err(SetupError::ConnectionFailure(
            LocalProtocolConnectionError::RecvTimeout(_)
        )))
    ));
}

#[test]
fn two_non_starting_players_fail() {
    let (conn1, conn2) = LocalProtocolConnection::new_pair();

    let handle1 = std::thread::spawn(move || {
        Protocol::<PedersenCommitment, _>::new(conn1).setup(false, &DEFAULT_PIECE_SETUP)
    });
    let handle2 = std::thread::spawn(move || {
        Protocol::<PedersenCommitment, _>::new(conn2).setup(false, &DEFAULT_PIECE_SETUP)
    });

    let res1 = handle1.join();
    let res2 = handle2.join();
    eprintln!("Thread 1 result: {:?}", res1);
    eprintln!("Thread 2 result: {:?}", res2);
    assert!(matches!(
        res1,
        Ok(Err(SetupError::ConnectionFailure(
            LocalProtocolConnectionError::DeserializeFailed(_)
        )))
    ));
    assert!(matches!(
        res2,
        Ok(Err(SetupError::ConnectionFailure(
            LocalProtocolConnectionError::DeserializeFailed(_)
        )))
    ));
}

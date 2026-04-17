mod common;

use std::{
    thread::sleep,
    time::{Duration, Instant},
};

use cryptego_commit::pedersen::PedersenCommitment;
use cryptego_core::{
    game::{GameEngine, MoveError, PollPeerMoveError},
    model::{EnemyPiece, FriendlyPiece, Piece, Position, Rank},
    protocol::{
        setup::{SetupError, SetupOutput},
        Protocol,
    },
};

use crate::common::{connection::LocalProtocolConnection, DEFAULT_PIECE_SETUP};

async fn make_setup_task(
    transport: LocalProtocolConnection,
    is_starting_player: bool,
    ranks: &[Rank; 40],
) -> Result<SetupOutput<PedersenCommitment>, SetupError> {
    let mut p = Protocol::new(transport);
    p.setup(is_starting_player, ranks).await
}

#[tokio::test]
async fn setup_works() {
    let (conn1, conn2) = LocalProtocolConnection::new_pair();

    let handle1 = tokio::spawn(make_setup_task(conn1, true, &DEFAULT_PIECE_SETUP));
    let handle2 = tokio::spawn(make_setup_task(conn2, false, &DEFAULT_PIECE_SETUP));

    let res1 = handle1.await;
    let res2 = handle2.await;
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

#[tokio::test]
async fn two_starting_players_fail() {
    let (conn1, conn2) = LocalProtocolConnection::new_pair();

    let handle1 = tokio::spawn(make_setup_task(conn1, true, &DEFAULT_PIECE_SETUP));
    let handle2 = tokio::spawn(make_setup_task(conn2, true, &DEFAULT_PIECE_SETUP));

    let res1 = handle1.await;
    let res2 = handle2.await;
    eprintln!("Thread 1 result: {:?}", res1);
    eprintln!("Thread 2 result: {:?}", res2);
    assert!(matches!(res1, Ok(Err(SetupError::RecvError(_)))));
    assert!(matches!(res2, Ok(Err(SetupError::RecvError(_)))));
}

#[tokio::test]
async fn two_non_starting_players_fail() {
    let (conn1, conn2) = LocalProtocolConnection::new_pair();

    let handle1 = tokio::spawn(make_setup_task(conn1, false, &DEFAULT_PIECE_SETUP));
    let handle2 = tokio::spawn(make_setup_task(conn2, false, &DEFAULT_PIECE_SETUP));

    let res1 = handle1.await;
    let res2 = handle2.await;
    eprintln!("Thread 1 result: {:?}", res1);
    eprintln!("Thread 2 result: {:?}", res2);
    assert!(matches!(res1, Ok(Err(SetupError::WrongMessageReceived(_)))));
    assert!(matches!(res2, Ok(Err(SetupError::WrongMessageReceived(_)))));
}

#[tokio::test]
async fn game_works() {
    let (conn1, conn2) = LocalProtocolConnection::new_pair();

    let handle1: tokio::task::JoinHandle<Result<(), TestError>> = tokio::spawn(async {
        let mut protocol: Protocol<PedersenCommitment, LocalProtocolConnection> =
            Protocol::new(conn1);
        let setup_output = protocol.setup(true, &DEFAULT_PIECE_SETUP).await?;
        let mut game = GameEngine::new(protocol, setup_output);

        eprintln!("1: Moving a captain one space.");
        game.move_piece(Position(0, 3), Position(0, 4)).await?;

        eprintln!("1: Waiting for first peer move.");
        game.wait_for_peer_move().await?;

        eprintln!("1: Moving a scout several spaces.");
        game.move_piece(Position(1, 3), Position(1, 5)).await?;

        eprintln!("2: Waiting for second peer move.");
        game.wait_for_peer_move().await?;

        assert!(game.piece_at(Position(8, 3)).is_none());

        Ok(())
    });
    let handle2: tokio::task::JoinHandle<Result<(), TestError>> = tokio::spawn(async {
        let mut protocol: Protocol<PedersenCommitment, LocalProtocolConnection> =
            Protocol::new(conn2);
        let setup_output = protocol.setup(false, &DEFAULT_PIECE_SETUP).await?;
        let mut game = GameEngine::new(protocol, setup_output);

        eprintln!("2: Waiting for first peer move.");
        game.wait_for_peer_move().await?;

        eprintln!("2: Moving a captain.");
        game.move_piece(Position(0, 6), Position(0, 5)).await?;

        eprintln!("2: Waiting for second peer move.");
        game.wait_for_peer_move().await?;

        eprintln!("2: Moving a scout several spaces and battling.");
        game.move_piece(Position(8, 6), Position(8, 3)).await?;

        assert!(game.piece_at(Position(8, 3)).is_none());

        Ok(())
    });

    let start = Instant::now();
    loop {
        if handle1.is_finished() && handle2.is_finished() {
            let res1 = handle1.await;
            let res2 = handle2.await;
            eprintln!("Thread 1 result: {:?}", res1);
            eprintln!("Thread 2 result: {:?}", res2);
            break;
        }

        if start.elapsed() > Duration::from_secs(20) {
            panic!("this sucks");
        }

        sleep(Duration::from_secs(1));
    }
}

#[derive(Debug, thiserror::Error)]
enum TestError {
    #[error("failed during setup")]
    Setup(#[from] SetupError),
    #[error("failed while polling peer move")]
    PollPeerMove(#[from] PollPeerMoveError),
    #[error("failed while moving")]
    Move(#[from] MoveError),
}

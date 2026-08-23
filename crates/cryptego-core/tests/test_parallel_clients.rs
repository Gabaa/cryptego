mod common;

use std::time::Duration;

use cryptego_core::{
    commit::pedersen::PedersenCommitment,
    game::{GameEngine, GameError},
    model::{EnemyPiece, FriendlyPiece, Move, Piece, Player, Position, Rank},
    protocol::{
        Protocol,
        setup::{SetupError, SetupOutput},
    },
};
use tokio::time::timeout;

use crate::common::{DEFAULT_PIECE_SETUP, connection::LocalProtocolConnection};

async fn make_setup_task(
    transport: LocalProtocolConnection,
    is_starting_player: bool,
    ranks: &[Rank; 40],
) -> Result<SetupOutput<PedersenCommitment>, SetupError> {
    eprintln!("starting task. starting={is_starting_player}");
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
    for row in 0..4 {
        for col in 0..10 {
            let piece = pieces1.get(&(row, col).into());
            assert!(matches!(piece, Some(Piece::Friendly { .. })));
            let opposite_piece = pieces1.get(&(9 - row, 9 - col).into());
            assert!(matches!(opposite_piece, Some(Piece::Enemy { .. })));

            let piece = pieces2.get(&(row, col).into());
            assert!(matches!(piece, Some(Piece::Enemy { .. })));
            let opposite_piece = pieces2.get(&(9 - row, 9 - col).into());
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
                can_move: None,
                rank_com: cre,
                rank: None,
            }),
        )
        | (
            Piece::Enemy(EnemyPiece {
                move_com: cme,
                can_move: None,
                rank_com: cre,
                rank: None,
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

    let handle1: tokio::task::JoinHandle<Result<GameEngine<_, _>, TestError>> =
        tokio::spawn(async {
            let mut protocol: Protocol<PedersenCommitment, LocalProtocolConnection> =
                Protocol::new(conn1);
            let setup_output = protocol.setup(true, &DEFAULT_PIECE_SETUP).await?;
            let (mut game_ctx, commit_ctx) = setup_output.to_contexts();
            let mut game = GameEngine::new(protocol, commit_ctx);

            eprintln!("1: Moving a captain one space.");
            let mv = Move::new(Position(3, 0), Position(4, 0), Player::Local);
            game.move_piece(&mut game_ctx, mv).await?;

            eprintln!("1: Waiting for first peer move.");
            let mv = game
                .receive_peer_move(&game_ctx)
                .await?
                .into_move()
                .unwrap();
            game.move_piece(&mut game_ctx, mv).await?;

            eprintln!("1: Moving a scout several spaces.");
            let mv = Move::new(Position(3, 1), Position(5, 1), Player::Local);
            game.move_piece(&mut game_ctx, mv).await?;

            eprintln!("1: Waiting for second peer move.");
            let mv = game
                .receive_peer_move(&game_ctx)
                .await?
                .into_move()
                .unwrap();
            game.move_piece(&mut game_ctx, mv).await?;

            let piece = game_ctx.piece_at(Position(3, 8));
            assert!(piece.is_none(), "expected piece {piece:?} to be none");

            Ok(game)
        });
    let handle2: tokio::task::JoinHandle<Result<GameEngine<_, _>, TestError>> =
        tokio::spawn(async {
            let mut protocol: Protocol<PedersenCommitment, LocalProtocolConnection> =
                Protocol::new(conn2);
            let setup_output = protocol.setup(false, &DEFAULT_PIECE_SETUP).await?;
            let (mut game_ctx, commit_ctx) = setup_output.to_contexts();
            let mut game = GameEngine::new(protocol, commit_ctx);

            eprintln!("2: Waiting for first peer move.");
            let mv = game
                .receive_peer_move(&game_ctx)
                .await?
                .into_move()
                .unwrap();
            game.move_piece(&mut game_ctx, mv).await?;

            eprintln!("2: Moving a captain.");
            let mv = Move::new(Position(6, 0), Position(5, 0), Player::Local);
            game.move_piece(&mut game_ctx, mv).await?;

            eprintln!("2: Waiting for second peer move.");
            let mv = game
                .receive_peer_move(&game_ctx)
                .await?
                .into_move()
                .unwrap();
            game.move_piece(&mut game_ctx, mv).await?;

            eprintln!("2: Moving a scout several spaces and battling.");
            let mv = Move::new(Position(6, 8), Position(3, 8), Player::Local);
            game.move_piece(&mut game_ctx, mv).await?;

            let piece = game_ctx.piece_at(Position(3, 8));
            assert!(piece.is_none(), "expected piece {piece:?} to be none");

            Ok(game)
        });

    let res1 = timeout(Duration::from_secs(30), handle1).await.unwrap();
    let res2 = timeout(Duration::from_secs(30), handle2).await.unwrap();
    eprintln!("Thread 1 result: {:?}", res1);
    eprintln!("Thread 2 result: {:?}", res2);
    assert!(matches!(res1, Ok(Ok(_))));
    assert!(matches!(res2, Ok(Ok(_))));
}

#[derive(Debug, thiserror::Error)]
enum TestError {
    #[error("SetupError: {0}")]
    Setup(#[from] SetupError),
    #[error("GameError: {0}")]
    Game(#[from] GameError),
}

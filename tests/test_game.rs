mod common;

use crate::common::{MockProtocolConnection, DEFAULT_PIECE_SETUP};
use stratego_p2p::commitment::pedersen::PedersenCommitment;
use stratego_p2p::model::Rank::Captain;
use stratego_p2p::protocol::game::{GameError, GameState};
use stratego_p2p::protocol::setup::{setup, SetupError, SetupOutput};
use stratego_p2p::protocol::Piece;

#[test]
#[ignore]
fn can_move_captain() {
    let mut state = default_game_state(true).unwrap();

    // let res = state.piece_at(&(0, 3));
    // assert!(
    //     matches!(res, Some(Piece::Friendly { rank: Captain, .. }),),
    //     "expected friendly captain, got {:?}",
    //     res
    // );
    // assert!(state.piece_at(&(0, 4)).is_none());
    //
    // assert!(state.perform_move((0, 3), (0, 4)).is_ok());
    // assert!(state.piece_at(&(0, 3)).is_none());
    // assert!(matches!(
    //     state.piece_at(&(0, 4)),
    //     Some(Piece::Friendly { rank: Captain, .. })
    // ));
}

#[test]
#[ignore]
fn cannot_move_bomb() {
    let mut state = default_game_state(true).unwrap();

    // Move Scout up
    // assert!(state.perform_move((1, 3), (1, 4)).is_ok());
    // // Move Sergeant up
    // assert!(state.perform_move((1, 2), (1, 3)).is_ok());
    // // Move Bomb up
    // assert!(matches!(
    //     state.perform_move((1, 1), (1, 2)),
    //     Err(GameError::ImmobilePieceMoved)
    // ));
}

#[test]
#[ignore]
fn cannot_move_enemy() {
    let mut state = default_game_state(true).unwrap();

    // assert!(matches!(
    //     state.perform_move((0, 6), (0, 5)),
    //     Err(GameError::EnemyPieceMoved)
    // ));
}

#[test]
#[ignore]
fn cannot_move_nothing() {
    let mut state = default_game_state(true).unwrap();

    // assert!(matches!(
    //     state.perform_move((0, 4), (0, 5)),
    //     Err(GameError::NoPieceAtOrigin),
    // ))
}

fn default_game_state(
    starting_player: bool,
) -> Result<SetupOutput<PedersenCommitment>, SetupError> {
    let conn = MockProtocolConnection::new();
    setup(&conn, starting_player, &DEFAULT_PIECE_SETUP)
}

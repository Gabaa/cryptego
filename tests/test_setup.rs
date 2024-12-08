mod common;

use crate::common::{MockProtocolConnection, DEFAULT_PIECE_SETUP};
use stratego_p2p::commitment::pedersen::PedersenCommitment;
use stratego_p2p::state::setup::SetupState;
use stratego_p2p::state::Piece;

#[test]
fn setup_works() {
    let mut state = SetupState::<PedersenCommitment>::new(true);

    for x in 0..10 {
        for y in 0..4 {
            let res = state.add_piece((x, y), DEFAULT_PIECE_SETUP[x * 4 + y]);
            assert!(matches!(res, Ok(())), "Adding piece failed with {:?}", res);
        }
    }

    let conn = MockProtocolConnection::new();

    let state = state.setup(&conn).unwrap();

    assert_eq!(state.pieces_left(), 80);

    for x in 0..10 {
        for y in 0..4 {
            let piece = state.piece_at(&(x, y));
            assert!(matches!(piece, Some(Piece::Friendly { .. })));
            let opposite_piece = state.piece_at(&(9 - x, 9 - y));
            assert!(matches!(opposite_piece, Some(Piece::Enemy { .. })));
        }
    }
}

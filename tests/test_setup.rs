mod common;

use crate::common::{MockProtocolConnection, DEFAULT_PIECE_SETUP};
use stratego_p2p::protocol::setup::setup;
use stratego_p2p::protocol::Piece;

#[test]
fn setup_works() {
    let conn = MockProtocolConnection::new();

    let state = setup(&conn, true, &DEFAULT_PIECE_SETUP).unwrap();

    assert_eq!(state.piece_map.len(), 80);

    for x in 0..10 {
        for y in 0..4 {
            let piece = state.piece_map.get(&(x, y));
            assert!(matches!(piece, Some(Piece::Friendly { .. })));
            let opposite_piece = state.piece_map.get(&(9 - x, 9 - y));
            assert!(matches!(opposite_piece, Some(Piece::Enemy { .. })));
        }
    }
}

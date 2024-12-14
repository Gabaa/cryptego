mod common;

use crate::common::{default_setup_state, MockProtocolConnection};
use stratego_p2p::protocol::Piece;

#[test]
fn setup_works() {
    let state = default_setup_state(true).unwrap();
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

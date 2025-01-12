use std::collections::HashMap;

use anyhow::Result;
use stratego_p2p_core::{
    commitment::pedersen::{ParameterSet, PedersenCommitment},
    conn::ProtocolConnection,
    model::{Piece, Position},
    protocol::setup::SetupOutput,
};

#[derive(Debug)]
pub struct GameState<Conn: ProtocolConnection<PedersenCommitment>> {
    pp: ParameterSet,
    opponent_pp: ParameterSet,
    piece_map: HashMap<Position, Piece<PedersenCommitment>>,
    conn: Conn,
}

impl<Conn: ProtocolConnection<PedersenCommitment>> GameState<Conn> {
    pub fn new(conn: Conn, setup_output: SetupOutput<PedersenCommitment>) -> Self {
        Self {
            pp: setup_output.pp,
            opponent_pp: setup_output.opponent_pp,
            piece_map: setup_output.piece_map,
            conn,
        }
    }

    pub fn perform_move(&mut self, origin: Position, destination: Position) -> Result<()> {
        // match (pieces.get(&origin), pieces.get(&destination)) {
        //     (None, _) => Err(PlayError::NoPieceAtOrigin),
        //     (Some(Piece::Enemy { .. }), _) => Err(PlayError::EnemyPieceMoved),
        //     (
        //         Some(Piece::Friendly {
        //             rank: Rank::Flag | Rank::Bomb,
        //             ..
        //         }),
        //         _,
        //     ) => Err(PlayError::ImmobilePieceMoved),
        //     (
        //         Some(Piece::Friendly {
        //             rank,
        //             move_com,
        //             rank_com,
        //         }),
        //         None,
        //     ) => {
        //         // TODO
        //         // let x = pieces.remove(&origin).ok_or(PlayError::NoPieceAtOrigin)?;
        //         //
        //         // match pieces.insert(destination, x) {
        //         //     None => Ok(()),
        //         //     Some(_) => Ok(()),
        //         // }
        //
        //         Err(PlayError::ImmobilePieceMoved)
        //     }
        // }

        todo!()
    }
}

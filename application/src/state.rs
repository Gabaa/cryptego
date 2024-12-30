use std::collections::HashMap;

use stratego_p2p_core::{
    commitment::pedersen::{ParameterSet, PedersenCommitment},
    model::{Piece, Position},
    protocol::setup::SetupOutput,
};

pub struct GameState {
    pp: ParameterSet,
    piece_map: HashMap<Position, Piece<PedersenCommitment>>,
}

impl GameState {
    pub fn new(pp: ParameterSet, setup_output: SetupOutput<PedersenCommitment>) -> Self {
        Self {
            pp,
            piece_map: setup_output.piece_map,
        }
    }
}

// pub fn perform_move<CS: CommitmentScheme>(
//     pieces: &HashMap<Position, Piece<CS>>,
//     origin: Position,
//     destination: Position,
// ) -> Result<MoveResult<CS>, PlayError> {
//     match (pieces.get(&origin), pieces.get(&destination)) {
//         (None, _) => Err(PlayError::NoPieceAtOrigin),
//         (Some(Piece::Enemy { .. }), _) => Err(PlayError::EnemyPieceMoved),
//         (
//             Some(Piece::Friendly {
//                 rank: Rank::Flag | Rank::Bomb,
//                 ..
//             }),
//             _,
//         ) => Err(PlayError::ImmobilePieceMoved),
//         (
//             Some(Piece::Friendly {
//                 rank,
//                 move_com,
//                 rank_com,
//             }),
//             None,
//         ) => {
//             // TODO
//             // let x = pieces.remove(&origin).ok_or(PlayError::NoPieceAtOrigin)?;
//             //
//             // match pieces.insert(destination, x) {
//             //     None => Ok(()),
//             //     Some(_) => Ok(()),
//             // }
//
//             Err(PlayError::ImmobilePieceMoved)
//         }
//     }
// }

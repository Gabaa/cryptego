use std::{collections::HashMap, error::Error, iter::zip};
use strum::{Display, IntoEnumIterator};

use crate::{
    commitment::AdditiveCommitmentScheme,
    conn::ProtocolConnection,
    model::{KnownCommitment, Piece, Position, Rank},
    protocol::poscv::{
        prove_shuffled_commitment_values, verify_shuffled_commitment_values, ProofInput, VerifyInfo,
    },
};

#[derive(Debug)]
pub struct SetupOutput<CS: AdditiveCommitmentScheme> {
    pub pp: CS::PublicParameters,
    pub opponent_pp: CS::PublicParameters,
    pub piece_map: HashMap<Position, Piece<CS>>,
}

/// Perform setup procedure.
pub fn setup<CS: AdditiveCommitmentScheme>(
    conn: &mut impl ProtocolConnection<CS>,
    starting_player: bool,
    ranks: &[Rank; 40],
) -> Result<SetupOutput<CS>, SetupError> {
    if !ready_for_setup(ranks) {
        return Err(SetupError::NotAllPiecesHaveBeenPlaced);
    }

    let friendly_pieces;
    let pp;
    let opponent_pieces;
    let opponent_pp;
    if starting_player {
        (pp, friendly_pieces) = send_and_prove_setup(conn, ranks)?;
        (opponent_pp, opponent_pieces) = receive_and_verify_setup(conn)?;
    } else {
        (opponent_pp, opponent_pieces) = receive_and_verify_setup(conn)?;
        (pp, friendly_pieces) = send_and_prove_setup(conn, ranks)?;
    }

    let mut piece_map = HashMap::with_capacity(80);
    for (i, piece) in friendly_pieces.into_iter().enumerate() {
        piece_map.insert(index_to_position(i, starting_player), piece);
    }
    for (i, piece) in opponent_pieces.into_iter().enumerate() {
        piece_map.insert(index_to_position(i, !starting_player), piece);
    }

    Ok(SetupOutput {
        pp,
        opponent_pp,
        piece_map,
    })
}

fn ready_for_setup(pieces: &[Rank; 40]) -> bool {
    Rank::iter()
        .all(|rank| pieces.iter().filter(|&piece| *piece == rank).count() == rank.placement_limit())
}

fn send_and_prove_setup<CS: AdditiveCommitmentScheme>(
    conn: &mut impl ProtocolConnection<CS>,
    ranks: &[Rank; 40],
) -> Result<(CS::PublicParameters, Vec<Piece<CS>>), SetupError> {
    // Get public parameters
    let pp = conn.recv_public_parameters();

    // Create commitments
    let known_rank_commitments: Vec<KnownCommitment<CS>> =
        ranks.iter().cloned().map(create_commitment(&pp)).collect();
    let known_move_commitments: Vec<KnownCommitment<CS>> = ranks
        .iter()
        .map(|rank| rank.can_move())
        .map(create_commitment(&pp))
        .collect();

    // Send commitments
    let rank_commitments: Vec<CS::Commitment> = known_rank_commitments
        .iter()
        .map(|c| c.commitment().clone())
        .collect();
    conn.send_commitments(&rank_commitments);
    let move_commitments: Vec<CS::Commitment> = known_move_commitments
        .iter()
        .map(|c| c.commitment().clone())
        .collect();
    conn.send_commitments(&move_commitments);

    // Prove correct rank commitments
    let rank_proof_input = ProofInput::new(&pp, &known_rank_commitments);
    prove_shuffled_commitment_values(conn, rank_proof_input);

    // Prove correct move commitments
    let move_proof_input = ProofInput::new(&pp, &known_move_commitments);
    prove_shuffled_commitment_values(conn, move_proof_input);

    // Prove move matches rank
    let known_move_rank_commitments: Vec<KnownCommitment<CS>> =
        zip(&known_move_commitments, &known_rank_commitments)
            .map(|(cm, cr)| cm.add(cr, &pp))
            .collect();
    let move_rank_proof_input = ProofInput::new(&pp, &known_move_rank_commitments);
    prove_shuffled_commitment_values(conn, move_rank_proof_input);

    // Store pieces
    Ok((
        pp,
        zip(ranks, zip(known_rank_commitments, known_move_commitments))
            .map(|(&rank, (rank_com, move_com))| Piece::Friendly {
                rank,
                move_com,
                rank_com,
            })
            .collect(),
    ))
}

fn create_commitment<CS: AdditiveCommitmentScheme, T: Into<CS::Value>>(
    pp: &CS::PublicParameters,
) -> impl FnMut(T) -> KnownCommitment<CS> + '_ {
    move |v| {
        let value = v.into();
        let (commitment, randomness) = CS::commit(pp, &value);
        KnownCommitment::new(value, randomness, commitment)
    }
}

fn receive_and_verify_setup<CS: AdditiveCommitmentScheme>(
    conn: &mut impl ProtocolConnection<CS>,
) -> Result<(CS::PublicParameters, Vec<Piece<CS>>), SetupError> {
    // Generate and send public parameters
    let pp = CS::generate_public_parameters(256);
    conn.send_public_parameters(&pp);

    // Receive commitments
    let rank_commitments = conn.recv_commitments();
    let move_commitments = conn.recv_commitments();

    // Verify correct rank commitments
    let mut rank_counts = HashMap::new();
    Rank::iter().for_each(|rank| {
        let val = CS::Value::from(rank);
        rank_counts.insert(val, rank.placement_limit());
    });
    let verify_info = VerifyInfo::new(&pp, rank_commitments.iter().collect(), rank_counts);
    verify_shuffled_commitment_values(conn, verify_info)?;

    // Verify correct move commitments
    let mut move_counts = HashMap::new();
    Rank::iter().for_each(|rank| {
        let val = CS::Value::from(rank.can_move());
        *move_counts.entry(val).or_insert(0) += rank.placement_limit();
    });
    let verify_info = VerifyInfo::new(&pp, move_commitments.iter().collect(), move_counts);
    verify_shuffled_commitment_values(conn, verify_info)?;

    // Verify move matches rank
    let move_rank_commitments: Vec<CS::Commitment> = zip(&move_commitments, &rank_commitments)
        .map(|(cm, cr)| CS::add_commitments(&pp, cm, cr))
        .collect();
    let mut move_rank_counts = HashMap::new();
    Rank::iter().for_each(|rank| {
        let val = CS::Value::from(rank) + CS::Value::from(rank.can_move());
        *move_rank_counts.entry(val).or_insert(0) += rank.placement_limit();
    });
    let verify_info = VerifyInfo::new(
        &pp,
        move_rank_commitments.iter().collect(),
        move_rank_counts,
    );
    verify_shuffled_commitment_values(conn, verify_info)?;

    // Return verified pieces
    Ok((
        pp,
        zip(rank_commitments, move_commitments)
            .map(|(rank_com, move_com)| Piece::Enemy { move_com, rank_com })
            .collect(),
    ))
}

fn index_to_position(index: usize, starting_player: bool) -> Position {
    if starting_player {
        (index % 10, index / 10)
    } else {
        (9 - (index % 10), 9 - (index / 10))
    }
}

#[derive(Debug, Display)]
pub enum SetupError {
    TooManyFriendlyWithRank(Rank),
    TooManyEnemyWithRank(Rank),
    OutsideStartingArea(Position),
    NotAllPiecesHaveBeenPlaced,
    CommitmentSchemeParametersInvalid,
    MultiplePiecesInSamePosition(Position),
    InvalidPermutationAndBlinding,
    OpenFailed,
    CommitmentContainsInvalidRank,
    WrongNumberOfUniqueValues,
    MissingExpectedValue,
    UnexpectedNumberOfValues,
}

impl Error for SetupError {}

#[cfg(test)]
mod tests {
    // use super::*;
    // use crate::commitment::pedersen::PedersenCommitment;
    // use crate::model::Rank::{Bomb, Marshall, Miner, Spy};
    //
    // #[test]
    // fn add_piece() {
    //     let mut state = SetupState::<PedersenCommitment>::new(true);
    //     assert!(state.pieces.iter().all(|p| p.is_none()));
    //
    //     assert!(state.add_piece((0, 0), Bomb).is_ok());
    //     assert!(matches!(state.pieces[0], Some(Bomb)));
    //
    //     assert!(state.add_piece((1, 2), Marshall).is_ok());
    //     assert!(matches!(state.pieces[21], Some(Marshall)));
    // }
    //
    // #[test]
    // fn add_piece_overwrite() {
    //     let mut state = SetupState::<PedersenCommitment>::new(true);
    //     assert!(state.pieces.iter().all(|p| p.is_none()));
    //
    //     assert!(matches!(state.add_piece((1, 2), Miner), Ok(())));
    //     assert!(matches!(state.pieces[21], Some(Miner)));
    //
    //     assert!(matches!(state.add_piece((1, 2), Spy), Ok(())));
    //     assert!(matches!(state.pieces[21], Some(Spy)));
    // }
    //
    // #[test]
    // fn add_piece_too_many() {
    //     let mut state = SetupState::<PedersenCommitment>::new(true);
    //     assert!(state.pieces.iter().all(|p| p.is_none()));
    //
    //     assert!(matches!(state.add_piece((1, 2), Marshall), Ok(())));
    //
    //     assert!(matches!(
    //         state.add_piece((3, 3), Marshall),
    //         Err(SetupError::TooManyFriendlyWithRank(Marshall))
    //     ));
    // }
    //
    // #[test]
    // fn add_piece_not_too_many_in_same_position() {
    //     let mut state = SetupState::<PedersenCommitment>::new(true);
    //     assert!(state.pieces.iter().all(|p| p.is_none()));
    //
    //     assert!(matches!(state.add_piece((1, 2), Marshall), Ok(())));
    //
    //     assert!(matches!(state.add_piece((1, 2), Marshall), Ok(())));
    // }
    //
    // #[test]
    // fn add_piece_on_opponents_side() {
    //     let mut state = SetupState::<PedersenCommitment>::new(true);
    //     assert!(matches!(
    //         state.add_piece((9, 9), Marshall),
    //         Err(SetupError::OutsideStartingArea((9, 9)))
    //     ));
    //
    //     let mut state = SetupState::<PedersenCommitment>::new(false);
    //     assert!(matches!(
    //         state.add_piece((0, 0), Marshall),
    //         Err(SetupError::OutsideStartingArea((0, 0)))
    //     ));
    // }
}

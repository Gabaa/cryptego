use rand::seq::SliceRandom;
use rand::thread_rng;
use std::collections::HashMap;
use std::iter::{repeat, repeat_with, zip};
use strum::{Display, IntoEnumIterator};

use crate::commitment::AdditiveCommitmentScheme;
use crate::conn::{ProtocolConnection, VerifierChoice};
use crate::model::Rank;
use crate::protocol::{Commitment, KnownCommitment, Piece, Position};

pub const PROOF_ITERATION_COUNT: usize = 20;

pub struct SetupOutput<CS: AdditiveCommitmentScheme> {
    pub piece_map: HashMap<Position, Piece<CS>>,
}

/// Perform setup procedure.
pub fn setup<CS: AdditiveCommitmentScheme>(
    conn: &impl ProtocolConnection<CS>,
    starting_player: bool,
    ranks: &[Rank; 40],
) -> Result<SetupOutput<CS>, SetupError> {
    if !ready_for_setup(ranks) {
        return Err(SetupError::NotAllPiecesHaveBeenPlaced);
    }

    let friendly_pieces;
    let enemy_pieces;
    if starting_player {
        friendly_pieces = send_and_prove_setup(conn, ranks)?;
        enemy_pieces = receive_and_verify_setup(conn)?;
    } else {
        enemy_pieces = receive_and_verify_setup(conn)?;
        friendly_pieces = send_and_prove_setup(conn, ranks)?;
    }

    let mut piece_map = HashMap::with_capacity(80);
    for (i, piece) in friendly_pieces.into_iter().enumerate() {
        piece_map.insert(index_to_position(i, starting_player), piece);
    }
    for (i, piece) in enemy_pieces.into_iter().enumerate() {
        piece_map.insert(index_to_position(i, !starting_player), piece);
    }

    Ok(SetupOutput { piece_map })
}

fn ready_for_setup(pieces: &[Rank; 40]) -> bool {
    Rank::iter().all(|rank| {
        pieces.iter().filter(|&piece| *piece == rank).count() == rank.placement_limit() as usize
    })
}

fn send_and_prove_setup<CS: AdditiveCommitmentScheme>(
    conn: &impl ProtocolConnection<CS>,
    ranks: &[Rank; 40],
) -> Result<Vec<Piece<CS>>, SetupError> {
    // Get public parameters
    let pp = conn.recv_public_parameters();

    // Create commitments
    let known_rank_commitments: Vec<KnownCommitment<CS>> = ranks
        .into_iter()
        .map(|&rank| rank as isize as u8)
        .map(create_commitment(&pp))
        .collect();
    let known_move_commitments: Vec<KnownCommitment<CS>> = ranks
        .into_iter()
        .map(|rank| rank.can_move() as u8)
        .map(create_commitment(&pp))
        .collect();

    // Send commitments
    let rank_commitments: Vec<CS::Commitment> = known_rank_commitments
        .iter()
        .map(|c| c.commitment.clone())
        .collect();
    conn.send_commitments(&rank_commitments);
    let move_commitments: Vec<CS::Commitment> = known_move_commitments
        .iter()
        .map(|c| c.commitment.clone())
        .collect();
    conn.send_commitments(&move_commitments);

    // Prove correct rank commitments
    for _ in 0..PROOF_ITERATION_COUNT {
        // Blind and shuffle commitments
        let (blinded_shuffled_rank_commitments, blinding_terms, permutation) =
            blind_and_shuffle(&pp, &known_rank_commitments);
        let bsr_commitments = blinded_shuffled_rank_commitments
            .iter()
            .map(|c| c.commitment.clone())
            .collect::<Vec<_>>();

        conn.send_commitments(&bsr_commitments);

        match conn.recv_choice() {
            VerifierChoice::RevealPermutationAndBlinding => {
                conn.send_permutation(&permutation);

                let values: Vec<CS::Value> =
                    blinding_terms.iter().map(|c| c.value.clone()).collect();
                let randomness: Vec<CS::Randomness> = blinding_terms
                    .iter()
                    .map(|c| c.randomness.clone())
                    .collect();
                conn.send_openings(&values, &randomness);
            }
            VerifierChoice::RevealInnerValues => {
                let values: Vec<CS::Value> = blinded_shuffled_rank_commitments
                    .iter()
                    .map(|c| c.value.clone())
                    .collect();
                let randomness: Vec<CS::Randomness> = blinded_shuffled_rank_commitments
                    .iter()
                    .map(|c| c.randomness.clone())
                    .collect();
                conn.send_openings(&values, &randomness);
            }
        }
    }

    // Prove correct move commitments
    for _ in 0..PROOF_ITERATION_COUNT {}

    // Prove move matches rank
    for _ in 0..PROOF_ITERATION_COUNT {}

    // Store pieces
    Ok(
        zip(ranks, zip(known_rank_commitments, known_move_commitments))
            .map(|(&rank, (rank_com, move_com))| Piece::Friendly {
                rank,
                move_com,
                rank_com,
            })
            .collect(),
    )
}

fn blind_and_shuffle<CS: AdditiveCommitmentScheme>(
    pp: &CS::PublicParameters,
    commitments: &[KnownCommitment<CS>],
) -> (
    Vec<KnownCommitment<CS>>,
    Vec<KnownCommitment<CS>>,
    [usize; 40],
) {
    let blinding_terms = blinding_terms(pp);
    let blinded_commitments: Vec<KnownCommitment<CS>> = zip(commitments, &blinding_terms)
        .map(|(r, z)| r.add(z, &pp))
        .collect();

    let permutation = generate_permutation();

    let mut shuffled_blinded_commitments: [Option<KnownCommitment<CS>>; 40] = repeat_with(|| None)
        .take(40)
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();
    for (i, blinded_commitment) in blinded_commitments.into_iter().enumerate() {
        let j = permutation[i];
        shuffled_blinded_commitments[j] = Some(blinded_commitment);
    }

    let shuffled_blinded_commitments = shuffled_blinded_commitments
        .into_iter()
        .map(|r| r.unwrap())
        .collect();

    (shuffled_blinded_commitments, blinding_terms, permutation)
}

fn create_commitment<'a, CS: AdditiveCommitmentScheme>(
    pp: &'a CS::PublicParameters,
) -> impl FnMut(u8) -> KnownCommitment<CS> + 'a {
    move |value| {
        let value = CS::Value::from(value);
        let (commitment, randomness) = CS::commit(&pp, &value);
        KnownCommitment::<CS> {
            value,
            randomness,
            commitment,
        }
    }
}

fn blinding_terms<CS: AdditiveCommitmentScheme>(
    pp: &CS::PublicParameters,
) -> Vec<KnownCommitment<CS>> {
    repeat(0u8).take(40).map(create_commitment(pp)).collect()
}

fn generate_permutation() -> [usize; 40] {
    let mut permutation: [usize; 40] = (0..40).collect::<Vec<_>>().try_into().unwrap();
    permutation.shuffle(&mut thread_rng());
    permutation
}

fn receive_and_verify_setup<CS: AdditiveCommitmentScheme>(
    conn: &impl ProtocolConnection<CS>,
) -> Result<Vec<Piece<CS>>, SetupError> {
    // Generate and send public parameters
    let pp = CS::generate_public_parameters(256);
    conn.send_public_parameters(&pp);

    // Receive commitments
    let rank_commitments = conn.recv_commitments();
    let move_commitments = conn.recv_commitments();

    // Verify correct rank commitments
    for _ in 0..PROOF_ITERATION_COUNT {
        let bsr = conn.recv_commitments();

        let choice = [
            VerifierChoice::RevealPermutationAndBlinding,
            VerifierChoice::RevealInnerValues,
        ]
        .choose(&mut thread_rng())
        .unwrap()
        .clone();
        conn.send_choice(choice);

        match choice {
            VerifierChoice::RevealPermutationAndBlinding => {
                let permutation = conn.recv_permutation();
                // TODO: check that it is a valid permutation

                // Assume that all the values are zero
                // TODO: don't send values, just randomness
                let (_, zero_randomness) = conn.recv_openings();

                // Test that applying permutation and adding zero commitments yields blinded and
                // shuffled commitments.
                let mut blinded = Vec::with_capacity(40);
                for i in 0..40 {
                    let zero_commitment = CS::commit_with_randomness(
                        &pp,
                        &CS::Value::from(0),
                        zero_randomness.get(i).unwrap(),
                    );
                    let rank_commitment = rank_commitments.get(i).unwrap();

                    blinded.push(CS::add_commitments(&pp, &zero_commitment, rank_commitment));
                }
                let reconstructed = permute(&blinded, &permutation);

                if bsr != reconstructed {
                    return Err(SetupError::InvalidPermutationAndBlinding);
                }
            }
            VerifierChoice::RevealInnerValues => {
                let (values, randomness) = conn.recv_openings();

                let mut rank_counter: HashMap<Rank, u8> = HashMap::new();
                for (v, (r, c)) in zip(&values, zip(&randomness, &bsr)) {
                    if !CS::open(&pp, v, r, c) {
                        return Err(SetupError::OpenFailed);
                    }
                    let r =
                        value_to_rank::<CS>(v).ok_or(SetupError::CommitmentContainsInvalidRank)?;

                    *rank_counter.entry(r).or_insert(0) += 1;
                }

                for (rank, count) in rank_counter {
                    if count != rank.placement_limit() {
                        return Err(SetupError::TooManyEnemyWithRank(rank));
                    }
                }
            }
        }
    }

    // Verify correct move commitments
    for _ in 0..PROOF_ITERATION_COUNT {}

    // Verify move matches rank
    for _ in 0..PROOF_ITERATION_COUNT {}

    // Return verified pieces
    Ok(zip(rank_commitments, move_commitments)
        .map(|(rank_com, move_com)| Piece::Enemy {
            move_com: Commitment::Closed(move_com),
            rank_com: Commitment::Closed(rank_com),
        })
        .collect())
}

/// `permutation` vec holds index of new position
fn permute<T: Clone>(values: &[T], permutation: &[usize]) -> Vec<T> {
    debug_assert_eq!(values.len(), permutation.len());

    let mut reverse_permutation = vec![0; permutation.len()];
    for i in 0..permutation.len() {
        reverse_permutation[permutation[i]] = i;
    }

    let mut permuted = Vec::with_capacity(values.len());
    for i in 0..values.len() {
        permuted.push(values[reverse_permutation[i]].clone());
    }

    permuted
}

fn value_to_rank<CS: AdditiveCommitmentScheme>(value: &CS::Value) -> Option<Rank> {
    for rank in Rank::iter() {
        if *value == CS::Value::from(rank as u8) {
            return Some(rank);
        }
    }
    None
}
// fn add_piece(&mut self, position: Position, rank: Rank) -> Result<(), SetupError> {
//     if !self.inside_area(position) {
//         return Err(SetupError::OutsideStartingArea(position));
//     }
//
//     let index = self.position_to_index(position, self.starting_player);
//     let existing_rank = self.pieces[index];
//     if existing_rank.is_some() && existing_rank.unwrap() == rank {
//         return Ok(());
//     }
//
//     let count = self
//         .pieces
//         .iter()
//         .flat_map(|r| r.into_iter())
//         .filter(|&&r| r == rank)
//         .count();
//     if count >= rank.placement_limit().into() {
//         return Err(SetupError::TooManyFriendlyWithRank(rank));
//     }
//
//     self.pieces[index] = Some(rank);
//
//     Ok(())
// }
//
// fn inside_area(&self, position: Position) -> bool {
//     let (x, y) = position;
//     if self.starting_player {
//         (0..=9).contains(&x) && (0..=3).contains(&y)
//     } else {
//         (0..=9).contains(&x) && (6..=9).contains(&y)
//     }
// }

fn position_to_index(position: Position, starting_player: bool) -> usize {
    if starting_player {
        position.0 + position.1 * 10
    } else {
        9 - position.0 + (9 - position.1) * 10
    }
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
}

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

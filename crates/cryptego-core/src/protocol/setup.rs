use std::{collections::HashMap, iter::zip};
use strum::IntoEnumIterator;
use tracing::{debug, info};

use crate::{
    commit::{AdditiveCommitmentScheme, CommitmentScheme},
    model::{
        CommitmentContext, EnemyPiece, FriendlyPiece, GameContext, KnownCommitment, Piece, Player,
        Position, Rank,
    },
    protocol::{
        Protocol,
        poscv::{ProofInput, VerifyInfo},
    },
    transport::{Message, Transport, TransportRecvError, TransportSendError},
};

impl<CS: AdditiveCommitmentScheme, T: Transport<CS>> Protocol<CS, T> {
    pub async fn setup(
        &mut self,
        is_starting_player: bool,
        ranks: &[Rank; 40],
    ) -> Result<SetupOutput<CS>, SetupError> {
        if !ready_for_setup(ranks) {
            return Err(SetupError::NotAllPiecesHaveBeenPlaced);
        }

        let friendly_pieces;
        let pp_own;
        let opponent_pieces;
        let pp_peer;
        if is_starting_player {
            (pp_own, friendly_pieces) = self.send_and_prove_setup(ranks).await?;
            (pp_peer, opponent_pieces) = self.receive_and_verify_setup().await?;
        } else {
            (pp_peer, opponent_pieces) = self.receive_and_verify_setup().await?;
            (pp_own, friendly_pieces) = self.send_and_prove_setup(ranks).await?;
        }

        let mut piece_map = HashMap::with_capacity(80);
        for (i, piece) in friendly_pieces.into_iter().enumerate() {
            piece_map.insert(index_to_position(i, is_starting_player), piece);
        }
        for (i, piece) in opponent_pieces.into_iter().enumerate() {
            piece_map.insert(index_to_position(i, !is_starting_player), piece);
        }

        info!("Setup complete!");

        Ok(SetupOutput {
            pp_own,
            pp_peer,
            piece_map,
            is_starting_player,
        })
    }

    async fn send_and_prove_setup(
        &mut self,
        ranks: &[Rank; 40],
    ) -> Result<(CS::PublicParameters, Vec<Piece<CS>>), SetupError> {
        info!("Sending setup and proving correctness...");

        // Get public parameters
        let Message::PublicParameters(pp) = self.transport.recv().await? else {
            return Err(SetupError::WrongMessageReceived(
                "expected public parameters",
            ));
        };

        // Create commitments
        let known_rank_commitments: Vec<KnownCommitment<CS>> = ranks
            .iter()
            .cloned()
            .map(|rank| rank as u32)
            .map(create_commitment(&pp))
            .collect();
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
        self.transport
            .send(Message::Commitments(rank_commitments))
            .await?;
        let move_commitments: Vec<CS::Commitment> = known_move_commitments
            .iter()
            .map(|c| c.commitment().clone())
            .collect();
        self.transport
            .send(Message::Commitments(move_commitments))
            .await?;

        // Prove correct rank commitments
        let rank_proof_input = ProofInput::new(&pp, &known_rank_commitments);
        self.prove_shuffled_commitment_values(rank_proof_input)
            .await?;

        // Prove correct move commitments
        let move_proof_input = ProofInput::new(&pp, &known_move_commitments);
        self.prove_shuffled_commitment_values(move_proof_input)
            .await?;

        // Prove move matches rank
        let known_move_rank_commitments: Vec<KnownCommitment<CS>> =
            zip(&known_move_commitments, &known_rank_commitments)
                .map(|(cm, cr)| cm.add(cr, &pp))
                .collect();
        let move_rank_proof_input = ProofInput::new(&pp, &known_move_rank_commitments);
        self.prove_shuffled_commitment_values(move_rank_proof_input)
            .await?;

        // Store pieces
        Ok((
            pp,
            zip(ranks, zip(known_rank_commitments, known_move_commitments))
                .map(|(&rank, (rank_com, move_com))| {
                    Piece::Friendly(FriendlyPiece {
                        rank,
                        move_com,
                        rank_com,
                    })
                })
                .collect(),
        ))
    }

    async fn receive_and_verify_setup(
        &mut self,
    ) -> Result<(CS::PublicParameters, Vec<Piece<CS>>), SetupError> {
        info!("Receiving peer setup and verifying correctness...");

        // Generate and send public parameters
        let pp = CS::generate_public_parameters(256);
        self.transport
            .send(Message::PublicParameters(pp.clone()))
            .await?;
        debug!("Sent public parameters.");

        // Receive commitments
        let Message::Commitments(rank_commitments) = self.transport.recv().await? else {
            return Err(SetupError::WrongMessageReceived(
                "expected rank commitments",
            ));
        };
        let Message::Commitments(move_commitments) = self.transport.recv().await? else {
            return Err(SetupError::WrongMessageReceived(
                "expected move commitments",
            ));
        };
        debug!("Received rank and move commitments.");

        // Verify correct rank commitments
        let mut rank_counts = HashMap::new();
        Rank::iter().for_each(|rank| {
            let val = CS::Value::from(rank as u32);
            rank_counts.insert(val, rank.placement_limit());
        });
        let verify_info = VerifyInfo::new(&pp, rank_commitments.iter().collect(), rank_counts);
        self.verify_shuffled_commitment_values(verify_info).await?;
        debug!("Verified rank commitments.");

        // Verify correct move commitments
        let mut move_counts = HashMap::new();
        Rank::iter().for_each(|rank| {
            let val = CS::Value::from(rank.can_move());
            *move_counts.entry(val).or_insert(0) += rank.placement_limit();
        });
        let verify_info = VerifyInfo::new(&pp, move_commitments.iter().collect(), move_counts);
        self.verify_shuffled_commitment_values(verify_info).await?;
        debug!("Verified move commitments.");

        // Verify move matches rank
        let move_rank_commitments: Vec<CS::Commitment> = zip(&move_commitments, &rank_commitments)
            .map(|(cm, cr)| CS::add_commitments(&pp, cm, cr))
            .collect();
        let mut move_rank_counts = HashMap::new();
        Rank::iter().for_each(|rank| {
            let val = CS::Value::from(rank as u32) + CS::Value::from(rank.can_move());
            *move_rank_counts.entry(val).or_insert(0) += rank.placement_limit();
        });
        let verify_info = VerifyInfo::new(
            &pp,
            move_rank_commitments.iter().collect(),
            move_rank_counts,
        );
        self.verify_shuffled_commitment_values(verify_info).await?;
        debug!("Verified that rank commitments match move commitments.");

        // Return verified pieces
        Ok((
            pp,
            zip(rank_commitments, move_commitments)
                .map(|(rank_com, move_com)| {
                    Piece::Enemy(EnemyPiece {
                        move_com,
                        can_move: None,
                        rank_com,
                        rank: None,
                    })
                })
                .collect(),
        ))
    }
}

#[derive(Debug)]
pub struct SetupOutput<CS: CommitmentScheme> {
    pub pp_own: CS::PublicParameters,
    pub pp_peer: CS::PublicParameters,
    pub piece_map: HashMap<Position, Piece<CS>>,
    pub is_starting_player: bool,
}

impl<CS: CommitmentScheme> SetupOutput<CS> {
    pub fn to_contexts(self) -> (GameContext<CS>, CommitmentContext<CS>) {
        let player_in_turn = if self.is_starting_player {
            Player::Local
        } else {
            Player::Peer
        };

        (
            GameContext::new(self.piece_map, player_in_turn),
            CommitmentContext::new(self.pp_own, self.pp_peer),
        )
    }
}

#[derive(thiserror::Error, Debug)]
pub enum SetupError {
    #[error("wrong message received: {0}")]
    WrongMessageReceived(&'static str),
    #[error("too many friendly pieces with rank")]
    TooManyFriendlyWithRank(Rank),
    #[error("too many enemy pieces with rank")]
    TooManyEnemyWithRank(Rank),
    #[error("piece placed outside starting area")]
    OutsideStartingArea(Position),
    #[error("not all pieces have been placed")]
    NotAllPiecesHaveBeenPlaced,
    #[error("commitment scheme parameters are invalid")]
    CommitmentSchemeParametersInvalid,
    #[error("multiple pieces at the same position")]
    MultiplePiecesInSamePosition(Position),
    #[error("invalid permutation and blinding")]
    InvalidPermutationAndBlinding,
    #[error("failed to open commitment")]
    OpenFailed,
    #[error("commitment contains an invalid rank")]
    CommitmentContainsInvalidRank,
    #[error("wrong number of unique values")]
    WrongNumberOfUniqueValues,
    #[error("missing expected value")]
    MissingExpectedValue,
    #[error("unexpected number of values")]
    UnexpectedNumberOfValues,
    #[error("invalid permutation")]
    InvalidPermutation,
    #[error("error while receiving: {0}")]
    RecvError(#[from] TransportRecvError),
    #[error("error while sending: {0}")]
    SendError(#[from] TransportSendError),
}

fn ready_for_setup(pieces: &[Rank; 40]) -> bool {
    Rank::iter()
        .all(|rank| pieces.iter().filter(|&piece| *piece == rank).count() == rank.placement_limit())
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

fn index_to_position(index: usize, starting_player: bool) -> Position {
    if starting_player {
        Position(index / 10, index % 10)
    } else {
        Position(9 - (index / 10), 9 - (index % 10))
    }
}

use std::{collections::HashMap, error::Error};

use strum::Display;

use crate::{
    commitment::CommitmentScheme,
    conn::ProtocolConnection,
    model::{EnemyPiece, FriendlyPiece, Piece, Position, Rank},
};

pub mod play;
pub mod poscv;
pub mod setup;

/// A trait for performing the setup procedure.
pub trait SetupProtocol<CS: CommitmentScheme> {
    /// Perform setup procedure.
    fn setup(
        conn: &mut impl ProtocolConnection<CS>,
        starting_player: bool,
        ranks: &[Rank; 40],
    ) -> Result<SetupOutput<CS>, SetupError>;
}

#[derive(Debug)]
pub struct SetupOutput<CS: CommitmentScheme> {
    pub pp: CS::PublicParameters,
    pub opponent_pp: CS::PublicParameters,
    pub piece_map: HashMap<Position, Piece<CS>>,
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
    InvalidPermutation,
}

impl Error for SetupError {}

/// A trait for taking moves during play.
pub trait PlayProtocol<CS: CommitmentScheme> {
    fn perform_move(
        conn: &mut impl ProtocolConnection<CS>,
        origin: Position,
        destination: Position,
        piece: &FriendlyPiece<CS>,
        destination_piece: Option<&EnemyPiece<CS>>,
    ) -> Result<PlayOutput, PlayError>;

    fn receive_move(conn: &mut impl ProtocolConnection<CS>) -> Result<MoveOutput, PlayError>;
}

pub struct PlayOutput {}

pub struct MoveOutput {}

#[derive(Debug, Display)]
pub enum PlayError {
    ImmobilePieceMoved,
    EnemyPieceMoved,
    MayNotOpenEnemyCommitment,
    MayNotReceiveFriendlyCommitmentOpening,
    WrongNumberOfOpenings,
    InvalidCommitmentOpening,
    InvalidMoveCommitmentValue,
    InvalidRankCommitmentValue,
}

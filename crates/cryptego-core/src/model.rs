use std::{cmp::Ordering, collections::HashMap};

use serde::{Deserialize, Serialize};
use strum::{Display, EnumIter};

use crate::commit::{AdditiveCommitmentScheme, CommitmentScheme};

const LAKE_POSITIONS: [Position; 8] = [
    Position(2, 4),
    Position(2, 5),
    Position(3, 4),
    Position(3, 5),
    Position(6, 4),
    Position(6, 5),
    Position(7, 4),
    Position(7, 5),
];

/// Current game state.
#[derive(Debug)]
pub struct GameContext<CS: CommitmentScheme> {
    pub player_in_turn: Player,
    pub pieces: HashMap<Position, Piece<CS>>,
    captured_pieces: Vec<Piece<CS>>,
    has_peer_conceded: bool,
}

impl<CS: CommitmentScheme> GameContext<CS> {
    pub fn new(pieces: HashMap<Position, Piece<CS>>, player_in_turn: Player) -> GameContext<CS> {
        GameContext {
            player_in_turn,
            pieces,
            captured_pieces: Vec::new(),
            has_peer_conceded: false,
        }
    }

    pub fn piece_at(&self, position: Position) -> Option<&Piece<CS>> {
        self.pieces.get(&position)
    }

    pub fn capture_piece(&mut self, position: &Position) {
        let piece = self.pieces.remove(position);
        if let Some(piece) = piece {
            self.captured_pieces.push(piece);
        }
    }

    pub fn peer_concedes(&mut self) {
        self.has_peer_conceded = true;
    }

    /// Check if one player has won, and if so, return that player.
    ///
    /// When this returns a value, the game is over.
    pub fn winner(&self) -> Option<Player> {
        // 1) If I have captured the peer's flag or the peer has conceded, I win!
        if self.is_enemy_flag_captured() || self.has_peer_conceded {
            return Some(Player::Local);
        }

        // 2) If my flag has been captured, the peer wins.
        if self.is_friendly_flag_captured() {
            return Some(Player::Peer);
        };

        // 3) If it is my turn and I have no movable pieces, the peer wins.
        if self.player_in_turn == Player::Local
            && !self
                .pieces
                .values()
                .flat_map(Piece::friendly)
                .any(|p| p.rank.can_move())
        {
            return Some(Player::Peer);
        };

        // A winner has not been decided yet.
        None
    }

    fn is_friendly_flag_captured(&self) -> bool {
        self.captured_pieces
            .iter()
            .flat_map(Piece::friendly)
            .any(|p| p.rank == Rank::Flag)
    }

    fn is_enemy_flag_captured(&self) -> bool {
        self.captured_pieces
            .iter()
            .flat_map(Piece::enemy)
            .any(|p| match p.rank {
                Some(rank) => rank == Rank::Flag,
                _ => panic!("Enemy piece without rank was captured!"),
            })
    }
}

/// Context for handling commitments.
#[derive(Debug)]
pub struct CommitmentContext<CS: CommitmentScheme> {
    pp_own: CS::PublicParameters,
    pp_peer: CS::PublicParameters,
}

impl<CS: CommitmentScheme> CommitmentContext<CS> {
    pub fn new(pp_own: CS::PublicParameters, pp_peer: CS::PublicParameters) -> Self {
        CommitmentContext { pp_own, pp_peer }
    }

    pub fn pp_own(&self) -> &CS::PublicParameters {
        &self.pp_own
    }

    pub fn pp_peer(&self) -> &CS::PublicParameters {
        &self.pp_peer
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Position(pub usize, pub usize);

impl From<(usize, usize)> for Position {
    fn from(value: (usize, usize)) -> Self {
        Position(value.0, value.1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use]
pub struct Move {
    pub origin: Position,
    pub destination: Position,
    pub acting_player: Player,
}

impl Move {
    pub fn new(origin: Position, destination: Position, acting_player: Player) -> Move {
        Move {
            origin,
            destination,
            acting_player,
        }
    }

    pub fn is_legal<CS: CommitmentScheme>(
        &self,
        ctx: &GameContext<CS>,
    ) -> Result<Vec<MoveLegalityCondition>, MoveLegalityError> {
        let mut conditions = Vec::new();

        if self.acting_player != ctx.player_in_turn {
            return Err(MoveLegalityError::NotInTurn);
        }

        let piece_at_origin = ctx
            .pieces
            .get(&self.origin)
            .ok_or(MoveLegalityError::NoPieceAtOrigin)?;

        if !piece_at_origin.belongs_to(self.acting_player) {
            return Err(MoveLegalityError::CannotMoveEnemyPiece);
        }

        // Assume the piece can move until it is proven otherwise.
        if !piece_at_origin.can_move().unwrap_or(true) {
            return Err(MoveLegalityError::CannotMoveUnmovablePiece);
        }

        // TODO store opened values in piece, use to give more specific answers

        for pos in self.path() {
            // Check that the piece is not moving into or over a lake.
            if LAKE_POSITIONS.contains(&pos) {
                return Err(MoveLegalityError::CannotMoveIntoLake);
            }

            // Check that the piece is not moving over any pieces, and is not moving into any friendly pieces.
            if let Some(piece) = ctx.piece_at(pos) {
                // Always disallowed!
                if piece.belongs_to(self.acting_player) {
                    return Err(MoveLegalityError::CannotMoveIntoOwnPiece);
                }

                // May move onto enemy piece only at the destination.
                if pos != self.destination {
                    return Err(MoveLegalityError::CannotMoveOverEnemyPiece);
                }

                // A battle will happen!
                // TODO: add a battle condition? maybe need to change the concept a bit for this.
            }
        }

        let d = self.distance();
        if d == 0 {
            return Err(MoveLegalityError::MustMovePiece);
        }
        if d >= 1 {
            // TODO: keep track of whether friendly pieces have moved, and only add condition if relevant
            conditions.push(MoveLegalityCondition::CheckCanMove)
        }
        if d > 1 {
            if self.abs_delta_row() != 0 && self.abs_delta_col() != 0 {
                return Err(MoveLegalityError::CannotMoveDiagonally);
            }

            let rank = match piece_at_origin {
                Piece::Friendly(friendly_piece) => Some(friendly_piece.rank),
                Piece::Enemy(enemy_piece) => enemy_piece.rank,
            };
            match rank {
                Some(Rank::Scout) | None => {}
                _ => {
                    return Err(MoveLegalityError::CannotMoveNonScoutMultipleSpaces);
                }
            }

            // TODO: keep track of whether friendly pieces are revealed, and only add condition if relevant
            conditions.push(MoveLegalityCondition::CheckIsScout);
        }

        Ok(conditions)
    }

    pub fn distance(&self) -> usize {
        self.abs_delta_row() + self.abs_delta_col()
    }

    pub fn delta_row(&self) -> isize {
        self.destination.0 as isize - self.origin.0 as isize
    }

    pub fn delta_col(&self) -> isize {
        self.destination.1 as isize - self.origin.1 as isize
    }

    pub fn abs_delta_row(&self) -> usize {
        self.destination.0.abs_diff(self.origin.0)
    }

    pub fn abs_delta_col(&self) -> usize {
        self.destination.1.abs_diff(self.origin.1)
    }

    pub fn path(&self) -> Vec<Position> {
        let distance = self.distance();
        let direction_row = self.delta_row() / distance as isize;
        let direction_col = self.delta_col() / distance as isize;

        let mut positions = Vec::with_capacity(distance);

        let mut curr = self.origin;
        for _ in 1..=distance {
            curr = Position(
                (curr.0 as isize + direction_row) as usize,
                (curr.1 as isize + direction_col) as usize,
            );
            positions.push(curr);
        }

        positions
    }
}

#[derive(Debug)]
pub enum MoveLegalityCondition {
    CheckCanMove,
    CheckIsScout,
}

#[derive(Debug, thiserror::Error)]
pub enum MoveLegalityError {
    #[error("Cannot move out of turn.")]
    NotInTurn,
    #[error("Cannot move opponent's pieces.")]
    CannotMoveEnemyPiece,
    #[error("No piece is present at the move's origin.")]
    NoPieceAtOrigin,
    #[error("Cannot move into own pieces.")]
    CannotMoveIntoOwnPiece,
    #[error("The piece cannot be moved.")]
    CannotMoveUnmovablePiece,
    #[error("A move must be to a different square.")]
    MustMovePiece,
    #[error("Pieces cannot move diagonally.")]
    CannotMoveDiagonally,
    #[error("Cannot move into the lake.")]
    CannotMoveIntoLake,
    #[error("Only a Scout can move more than one space.")]
    CannotMoveNonScoutMultipleSpaces,
    #[error("Cannot move over enemy pieces.")]
    CannotMoveOverEnemyPiece,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerMove {
    Move(Move),
    Concede,
}

impl PeerMove {
    pub fn into_move(&self) -> Option<Move> {
        match self {
            PeerMove::Move(mv) => Some(*mv),
            PeerMove::Concede => None,
        }
    }

    pub fn is_concede(&self) -> bool {
        matches!(self, PeerMove::Concede)
    }
}

#[derive(PartialEq, Eq, PartialOrd, EnumIter, Clone, Copy, Debug, Display, Hash)]
pub enum Rank {
    Flag = 0,
    Bomb = 1,
    Spy = 2,
    Scout = 3,
    Miner = 4,
    Sergeant = 5,
    #[strum(to_string = "Lieut.")]
    Lieutenant = 6,
    Captain = 7,
    Major = 8,
    Colonel = 9,
    General = 10,
    Marshall = 11,
}

impl Rank {
    pub fn can_move(&self) -> bool {
        *self != Self::Flag && *self != Self::Bomb
    }

    pub fn placement_limit(&self) -> usize {
        match self {
            Rank::Flag => 1,
            Rank::Bomb => 6,
            Rank::Spy => 1,
            Rank::Scout => 8,
            Rank::Miner => 5,
            Rank::Sergeant => 4,
            Rank::Lieutenant => 4,
            Rank::Captain => 4,
            Rank::Major => 3,
            Rank::Colonel => 2,
            Rank::General => 1,
            Rank::Marshall => 1,
        }
    }

    /// Returns whether this rank wins against `other`, returning None if this rank cannot attack.
    pub fn wins_battle_against(self, other: Self) -> Option<BattleOutcome> {
        match (self, other) {
            // Cannot move, and therefore cannot attack.
            (r1, _) if !r1.can_move() => None,
            // Everyone wins against a flag.
            (_, Rank::Flag) => Some(BattleOutcome::Win),
            // Miners win against bombs.
            (Rank::Miner, Rank::Bomb) => Some(BattleOutcome::Win),
            // Everyone else loses against bombs.
            (_, Rank::Bomb) => Some(BattleOutcome::Lose),
            // Spies win when ATTACKING Marshalls.
            (Rank::Spy, Rank::Marshall) => Some(BattleOutcome::Win),

            // All others are resolved by order.
            (r1, r2) => r1.partial_cmp(&r2).map(BattleOutcome::from),
        }
    }
}

#[derive(PartialEq, Debug, Display)]
pub enum BattleOutcome {
    Win,
    Lose,
    Draw,
}

impl From<Ordering> for BattleOutcome {
    fn from(value: Ordering) -> Self {
        match value {
            Ordering::Less => BattleOutcome::Lose,
            Ordering::Equal => BattleOutcome::Draw,
            Ordering::Greater => BattleOutcome::Win,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct KnownCommitment<CS: CommitmentScheme> {
    value: CS::Value,
    randomness: CS::Randomness,
    commitment: CS::Commitment,
    is_revealed: bool,
}

impl<CS: CommitmentScheme> KnownCommitment<CS> {
    pub fn new(value: CS::Value, randomness: CS::Randomness, commitment: CS::Commitment) -> Self {
        Self {
            value,
            randomness,
            commitment,
            is_revealed: false,
        }
    }

    pub fn value(&self) -> &CS::Value {
        &self.value
    }

    pub fn randomness(&self) -> &CS::Randomness {
        &self.randomness
    }

    pub fn commitment(&self) -> &CS::Commitment {
        &self.commitment
    }

    pub fn is_revealed(&self) -> bool {
        self.is_revealed
    }

    pub fn reveal(&mut self) {
        self.is_revealed = true;
    }
}

impl<CS: AdditiveCommitmentScheme> KnownCommitment<CS> {
    pub fn add(&self, rhs: &KnownCommitment<CS>, pp: &CS::PublicParameters) -> KnownCommitment<CS> {
        KnownCommitment {
            value: CS::add_values(pp, &self.value, &rhs.value),
            randomness: CS::add_randomness(pp, &self.randomness, &rhs.randomness),
            commitment: CS::add_commitments(pp, &self.commitment, &rhs.commitment),
            is_revealed: self.is_revealed | rhs.is_revealed,
        }
    }
}

#[derive(Debug)]
pub enum Piece<CS: CommitmentScheme> {
    Friendly(FriendlyPiece<CS>),
    Enemy(EnemyPiece<CS>),
}

impl<CS: CommitmentScheme> Piece<CS> {
    pub fn new_friendly(
        rank: Rank,
        move_com: KnownCommitment<CS>,
        rank_com: KnownCommitment<CS>,
    ) -> Piece<CS> {
        Piece::Friendly(FriendlyPiece {
            rank,
            move_com,
            rank_com,
        })
    }

    pub fn new_enemy(move_com: CS::Commitment, rank_com: CS::Commitment) -> Piece<CS> {
        Piece::Enemy(EnemyPiece {
            move_com,
            can_move: None,
            rank_com,
            rank: None,
        })
    }

    pub fn friendly(&self) -> Option<&FriendlyPiece<CS>> {
        match self {
            Piece::Friendly(friendly_piece) => Some(friendly_piece),
            Piece::Enemy(_) => None,
        }
    }

    pub fn enemy(&self) -> Option<&EnemyPiece<CS>> {
        match self {
            Piece::Friendly(_) => None,
            Piece::Enemy(enemy_piece) => Some(enemy_piece),
        }
    }

    pub fn belongs_to(&self, player: Player) -> bool {
        match self {
            Piece::Friendly(_) => player == Player::Local,
            Piece::Enemy(_) => player == Player::Peer,
        }
    }

    pub fn can_move(&self) -> Option<bool> {
        match self {
            Piece::Friendly(friendly_piece) => Some(friendly_piece.rank.can_move()),
            Piece::Enemy(enemy_piece) => enemy_piece.can_move,
        }
    }
}

#[derive(Debug)]
pub struct FriendlyPiece<CS: CommitmentScheme> {
    pub rank: Rank,
    pub move_com: KnownCommitment<CS>,
    pub rank_com: KnownCommitment<CS>,
}

#[derive(Debug)]
pub struct EnemyPiece<CS: CommitmentScheme> {
    pub move_com: CS::Commitment,
    pub can_move: Option<bool>,
    pub rank_com: CS::Commitment,
    pub rank: Option<Rank>,
}

#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Player {
    Local,
    Peer,
}

impl Player {
    pub fn other_player(&self) -> Self {
        match self {
            Player::Local => Player::Peer,
            Player::Peer => Player::Local,
        }
    }
}

#[cfg(test)]
mod tests {
    use strum::IntoEnumIterator;

    use super::*;

    #[test]
    fn test_flag_and_bomb_cannot_move() {
        assert!(!Rank::Flag.can_move());
        assert!(!Rank::Bomb.can_move());
    }

    #[test]
    fn test_can_move_matches_win() {
        for r1 in Rank::iter() {
            for r2 in Rank::iter() {
                assert_eq!(r1.wins_battle_against(r2).is_some(), r1.can_move())
            }
        }
    }

    #[test]
    fn test_all_win_against_flag() {
        for r in Rank::iter() {
            if !r.can_move() {
                continue;
            }

            assert!(matches!(
                r.wins_battle_against(Rank::Flag),
                Some(BattleOutcome::Win)
            ));
        }
    }

    #[test]
    fn test_only_miner_wins_against_bomb() {
        for r in Rank::iter() {
            if !r.can_move() {
                continue;
            }

            let win = r.wins_battle_against(Rank::Bomb).unwrap();
            if r == Rank::Miner {
                assert_eq!(win, BattleOutcome::Win, "{} should win against Bomb", r);
            } else {
                assert_eq!(win, BattleOutcome::Lose, "{} should lose against Bomb", r);
            }
        }
    }

    #[test]
    fn test_spy_wins_against_marshall() {
        assert!(matches!(
            Rank::Spy.wins_battle_against(Rank::Marshall),
            Some(BattleOutcome::Win)
        ))
    }

    #[test]
    fn test_marshall_wins_against_spy() {
        assert!(matches!(
            Rank::Marshall.wins_battle_against(Rank::Spy),
            Some(BattleOutcome::Win)
        ))
    }

    #[test]
    fn test_total_forty_pieces() {
        let piece_sum: usize = Rank::iter().map(|r| r.placement_limit()).sum();
        assert_eq!(piece_sum, 40);
    }

    #[test]
    fn move_path() {
        let mv = Move::new(Position(0, 0), Position(5, 0), Player::Local);
        let path = mv.path();
        assert_eq!(
            path,
            [
                Position(1, 0),
                Position(2, 0),
                Position(3, 0),
                Position(4, 0),
                Position(5, 0)
            ]
        );

        let mv = Move::new(Position(2, 2), Position(2, 7), Player::Local);
        let path = mv.path();
        assert_eq!(
            path,
            [
                Position(2, 3),
                Position(2, 4),
                Position(2, 5),
                Position(2, 6),
                Position(2, 7)
            ]
        );

        let mv = Move::new(Position(5, 2), Position(2, 2), Player::Local);
        let path = mv.path();
        assert_eq!(path, [Position(4, 2), Position(3, 2), Position(2, 2),]);
    }
}

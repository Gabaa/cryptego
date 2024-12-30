use std::cmp::Ordering;

use strum::{Display, EnumIter};

use crate::commitment::{AdditiveCommitmentScheme, CommitmentScheme};

pub type Position = (usize, usize);

#[derive(PartialEq, Eq, PartialOrd, EnumIter, Clone, Copy, Debug, Display, Hash)]
pub enum Rank {
    Flag = 0,
    Bomb = 1,
    Spy = 2,
    Scout = 3,
    Miner = 4,
    Sergeant = 5,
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
}

impl<CS: CommitmentScheme> KnownCommitment<CS> {
    pub fn new(value: CS::Value, randomness: CS::Randomness, commitment: CS::Commitment) -> Self {
        Self {
            value,
            randomness,
            commitment,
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
}

impl<CS: AdditiveCommitmentScheme> KnownCommitment<CS> {
    pub fn add(&self, rhs: &KnownCommitment<CS>, pp: &CS::PublicParameters) -> KnownCommitment<CS> {
        KnownCommitment {
            value: CS::add_values(pp, &self.value, &rhs.value),
            randomness: CS::add_randomness(pp, &self.randomness, &rhs.randomness),
            commitment: CS::add_commitments(pp, &self.commitment, &rhs.commitment),
        }
    }
}

#[derive(Debug)]
pub enum Piece<CS: CommitmentScheme> {
    Friendly {
        rank: Rank,
        move_com: KnownCommitment<CS>,
        rank_com: KnownCommitment<CS>,
    },
    Enemy {
        move_com: CS::Commitment,
        rank_com: CS::Commitment,
    },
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

            let win = r.wins_battle_against(Rank::Bomb);
            assert!(win.is_some());
            let w = win.unwrap();
            if r == Rank::Miner {
                assert_eq!(w, BattleOutcome::Win, "{} should not win against Bomb", r);
            } else {
                assert_eq!(w, BattleOutcome::Lose, "{} should not lose against Bomb", r);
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
}

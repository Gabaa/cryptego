use std::collections::HashMap;

use strum::Display;

use crate::model::{Piece, Rank};

pub type Position = (usize, usize);

#[derive(Default)]
pub struct SetupState {
    pieces: HashMap<Position, Rank>,
    starting_player: bool,
}

impl SetupState {
    pub fn add_piece(&mut self, position: Position, rank: Rank) -> Result<(), SetupError> {
        if !self.inside_area(position) {
            return Err(SetupError::OutsideStartingArea(position));
        }

        let existing_rank = self.pieces.get(&position);
        if existing_rank.is_some() && *existing_rank.unwrap() == rank {
            return Ok(());
        }

        let count = self.pieces.values().filter(|&&r| r == rank).count();
        if count >= rank.placement_limit().into() {
            return Err(SetupError::TooManyWithRank(rank));
        }

        self.pieces.insert(position, rank);

        Ok(())
    }

    fn inside_area(&self, position: Position) -> bool {
        let (x, y) = position;
        if self.starting_player {
            (0..=9).contains(&x) && (0..=3).contains(&y)
        } else {
            (0..=9).contains(&x) && (6..=9).contains(&y)
        }
    }

    /// Perform setup procedure.
    pub fn setup(self) -> GameState {
        todo!("not implemented")
    }
}

#[derive(Debug, Display)]
pub enum SetupError {
    TooManyWithRank(Rank),
    OutsideStartingArea(Position),
}

#[derive(Default)]
pub struct GameState {
    pieces: HashMap<Position, Piece>,
}

impl GameState {
    /// Perform a move.
    pub fn perform_move(&mut self, from_pos: Position, to_pos: Position) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_piece() {
        let mut s = SetupState {
            starting_player: true,
            ..Default::default()
        };
        assert!(s.pieces.is_empty());

        let res = s.add_piece((0, 0), Rank::Bomb);
        assert!(matches!(res, Ok(())));
        assert!(matches!(s.pieces.get(&(0, 0)), Some(Rank::Bomb)));

        let res = s.add_piece((1, 2), Rank::Marshall);
        assert!(matches!(res, Ok(())));
        assert!(matches!(s.pieces.get(&(1, 2)), Some(Rank::Marshall)));
    }

    #[test]
    fn test_add_piece_overwrite() {
        let mut s = SetupState {
            starting_player: true,
            ..Default::default()
        };
        assert!(s.pieces.is_empty());

        let res = s.add_piece((1, 2), Rank::Miner);
        assert!(matches!(res, Ok(())));
        assert!(matches!(s.pieces.get(&(1, 2)), Some(Rank::Miner)));

        let res = s.add_piece((1, 2), Rank::Spy);
        assert!(matches!(res, Ok(())));
        assert!(matches!(s.pieces.get(&(1, 2)), Some(Rank::Spy)));
    }

    #[test]
    fn test_add_piece_too_many() {
        let mut s = SetupState {
            starting_player: true,
            ..Default::default()
        };
        assert!(s.pieces.is_empty());

        assert!(matches!(s.add_piece((1, 2), Rank::Marshall), Ok(())));

        assert!(matches!(
            s.add_piece((3, 3), Rank::Marshall),
            Err(SetupError::TooManyWithRank(Rank::Marshall))
        ));
    }

    #[test]
    fn test_add_piece_not_too_many_in_same_position() {
        let mut s = SetupState {
            starting_player: true,
            ..Default::default()
        };
        assert!(s.pieces.is_empty());

        assert!(matches!(s.add_piece((1, 2), Rank::Marshall), Ok(())));

        assert!(matches!(s.add_piece((1, 2), Rank::Marshall), Ok(())));
    }

    #[test]
    fn test_add_piece_on_opponents_side() {
        let mut s = SetupState {
            starting_player: true,
            ..Default::default()
        };
        assert!(matches!(
            s.add_piece((9, 9), Rank::Marshall),
            Err(SetupError::OutsideStartingArea((9, 9)))
        ));

        let mut s = SetupState {
            starting_player: false,
            ..Default::default()
        };
        assert!(matches!(
            s.add_piece((0, 0), Rank::Marshall),
            Err(SetupError::OutsideStartingArea((0, 0)))
        ));
    }

    const VALID_SETUP: [Rank; 40] = [
        Rank::Flag,
        Rank::Bomb,
        Rank::Bomb,
        Rank::Bomb,
        Rank::Bomb,
        Rank::Bomb,
        Rank::Bomb,
        Rank::Spy,
        Rank::Scout,
        Rank::Scout,
        Rank::Scout,
        Rank::Scout,
        Rank::Scout,
        Rank::Scout,
        Rank::Scout,
        Rank::Scout,
        Rank::Miner,
        Rank::Miner,
        Rank::Miner,
        Rank::Miner,
        Rank::Miner,
        Rank::Sergeant,
        Rank::Sergeant,
        Rank::Sergeant,
        Rank::Sergeant,
        Rank::Lieutenant,
        Rank::Lieutenant,
        Rank::Lieutenant,
        Rank::Lieutenant,
        Rank::Captain,
        Rank::Captain,
        Rank::Captain,
        Rank::Captain,
        Rank::Major,
        Rank::Major,
        Rank::Major,
        Rank::Colonel,
        Rank::Colonel,
        Rank::General,
        Rank::Marshall,
    ];

    #[test]
    fn test_setup() {
        let mut state = SetupState {
            starting_player: true,
            ..Default::default()
        };

        for x in 0..10 {
            for y in 0..4 {
                let res = state.add_piece((x, y), VALID_SETUP[x * 4 + y]);
                assert!(matches!(res, Ok(())), "Adding piece failed with {:?}", res);
            }
        }

        let state = state.setup();

        for x in 0..10 {
            for y in 0..4 {
                assert!(state.pieces.contains_key(&(x, y)));

                assert!(matches!(
                    state.pieces.get(&(x, y)),
                    Some(Piece::Friendly { .. })
                ));
            }
        }
    }
}

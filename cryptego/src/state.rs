use std::{
    cmp::Ordering::{Equal, Greater, Less},
    collections::HashMap,
};

use anyhow::{bail, ensure, Result};
use cryptego_commit::pedersen::{ParameterSet, PedersenCommitment};
use cryptego_core::{
    model::{Piece, Position, Rank},
    protocol::{setup::SetupOutput, Protocol},
};

use crate::conn::ProtocolConnectionImpl;

const LAKE_POSITIONS: [Position; 8] = [
    Position(4, 2),
    Position(4, 3),
    Position(4, 6),
    Position(4, 7),
    Position(5, 2),
    Position(5, 3),
    Position(5, 6),
    Position(5, 7),
];

enum Direction {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug)]
pub struct GameState {
    pp: ParameterSet,
    opponent_pp: ParameterSet,
    piece_map: HashMap<Position, Piece<PedersenCommitment>>,
    protocol: Protocol<PedersenCommitment, ProtocolConnectionImpl>,
}

impl GameState {
    pub fn new(
        protocol: Protocol<PedersenCommitment, ProtocolConnectionImpl>,
        setup_output: SetupOutput<PedersenCommitment>,
    ) -> Self {
        Self {
            pp: setup_output.pp,
            opponent_pp: setup_output.opponent_pp,
            piece_map: setup_output.piece_map,
            protocol,
        }
    }

    pub fn perform_move(&mut self, origin: Position, destination: Position) -> Result<()> {
        todo!()
        /*
        match (
            self.piece_map.get(&origin),
            self.piece_map.get(&destination),
        ) {
            // Disallowed cases
            (None, _) => Err(anyhow!("no piece located at origin")),
            (Some(Piece::Enemy { .. }), _) => Err(anyhow!("tried to move enemy piece")),
            (Some(Piece::Friendly { .. }), Some(Piece::Friendly { .. })) => {
                Err(anyhow!("cannot move onto friendly piece"))
            }

            // Allowed cases
            (Some(Piece::Friendly(piece)), None) => {
                self.check_move_legality(origin, destination, piece.rank)?;

                let _ = PlayProtocolImpl::perform_move(
                    &mut self.conn,
                    origin,
                    destination,
                    piece,
                    None,
                );

                let moved_piece = self.piece_map.remove(&origin).unwrap();
                self.piece_map.insert(destination, moved_piece);

                todo!()
            }
            (Some(Piece::Friendly(piece)), Some(Piece::Enemy(destination_piece))) => {
                self.check_battle_legality(origin, destination, piece.rank)?;

                todo!()
            }
        }
        */
    }

    fn check_move_legality(
        &self,
        origin: Position,
        destination: Position,
        rank: Rank,
    ) -> Result<()> {
        let direction = match (origin.0.cmp(&destination.0), origin.1.cmp(&destination.1)) {
            (Less, Equal) => Direction::Left,
            (Equal, Less) => Direction::Down,
            (Equal, Greater) => Direction::Up,
            (Greater, Equal) => Direction::Right,
            (Equal, Equal) => bail!("tried to move to origin"),
            _ => {
                bail!("tried to move diagonally")
            }
        };
        let distance = origin.manhattan_distance(&destination);

        match rank {
            Rank::Bomb | Rank::Flag => {
                bail!("tried to move immobile piece")
            }
            Rank::Scout => {
                // Possibly a Scout move.
            }
            _ => {
                // Normal move.
                ensure!(distance == 1, "tried to move non-scout more than one space");
            }
        }

        if rank != Rank::Scout && distance != 1 {
            bail!("tried to move non-scout more than one space");
        } else {
            for i in 1..=distance {
                todo!("{}", i)
            }
        }

        if LAKE_POSITIONS.contains(&destination) {
            bail!("tried to move onto lake")
        }

        todo!()
    }

    fn check_battle_legality(
        &self,
        origin: Position,
        destination: Position,
        rank: Rank,
    ) -> Result<()> {
        todo!()
    }
}

pub mod connection;

use rand::prelude::SliceRandom;
use stratego_p2p::commitment::CommitmentScheme;
use stratego_p2p::conn::ProtocolConnection;
use stratego_p2p::model::Rank;
use stratego_p2p::model::Rank::{
    Bomb, Captain, Colonel, Flag, General, Lieutenant, Major, Marshall, Miner, Scout, Sergeant, Spy,
};

#[rustfmt::skip]
pub const DEFAULT_PIECE_SETUP: [Rank; 40] = [
    Scout,      Miner,    Bomb,     Scout,      Miner,   Bomb,       Flag,  Bomb,       Miner,   Miner,
    Sergeant,   Bomb,     Sergeant, Major,      Colonel, Lieutenant, Bomb,  Lieutenant, Captain, Sergeant,
    Lieutenant, Sergeant, Bomb,     Spy,        General, Scout,      Major, Major,      Colonel, Scout,
    Captain,    Scout,    Scout,    Lieutenant, Scout,   Captain,    Miner, Marshall,   Scout,   Captain,
];

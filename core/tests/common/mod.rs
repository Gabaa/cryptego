pub mod connection;

use stratego_p2p_core::model::Rank;
use stratego_p2p_core::model::Rank::{
    Bomb, Captain, Colonel, Flag, General, Lieutenant, Major, Marshall, Miner, Scout, Sergeant, Spy,
};

#[rustfmt::skip]
#[allow(dead_code)]
pub const DEFAULT_PIECE_SETUP: [Rank; 40] = [
    Scout,      Miner,    Bomb,     Scout,      Miner,   Bomb,       Flag,  Bomb,       Miner,   Miner,
    Sergeant,   Bomb,     Sergeant, Major,      Colonel, Lieutenant, Bomb,  Lieutenant, Captain, Sergeant,
    Lieutenant, Sergeant, Bomb,     Spy,        General, Scout,      Major, Major,      Colonel, Scout,
    Captain,    Scout,    Scout,    Lieutenant, Scout,   Captain,    Miner, Marshall,   Scout,   Captain,
];

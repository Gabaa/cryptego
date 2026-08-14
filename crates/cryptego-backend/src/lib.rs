pub mod transport;
pub mod worker;

use cryptego_core::model::Rank::{
    self, Bomb, Captain, Colonel, Flag, General, Lieutenant, Major, Marshall, Miner, Scout,
    Sergeant, Spy,
};

// TODO: Get rid of this when you can set your own pieces.
#[rustfmt::skip]
pub const DEFAULT_PIECE_SETUP: [Rank; 40] = [
    Scout,      Miner,    Bomb,     Scout,      Miner,   Bomb,       Flag,  Bomb,       Miner,   Miner,
    Sergeant,   Bomb,     Sergeant, Major,      Colonel, Lieutenant, Bomb,  Lieutenant, Captain, Sergeant,
    Lieutenant, Sergeant, Bomb,     Spy,        General, Scout,      Major, Major,      Colonel, Scout,
    Captain,    Scout,    Scout,    Lieutenant, Scout,   Captain,    Miner, Marshall,   Scout,   Captain,
];

mod conn;

use anyhow::{Context, Result};
use clap::Parser;
use stratego_p2p_core::{
    model::Rank::{
        self, Bomb, Captain, Colonel, Flag, General, Lieutenant, Major, Marshall, Miner, Scout,
        Sergeant, Spy,
    },
    protocol::setup::setup,
};

#[derive(Parser, Debug)]
struct Args {
    /// Address of player to challenge
    #[arg(short, long)]
    addr: Option<String>,
}

fn main() -> Result<()> {
    let args = Args::parse();

    let starting_player = args.addr.is_some();
    let mut conn = match args.addr {
        Some(addr) => connect_to_host(addr).context("connecting to host")?,
        None => host()?,
    };

    println!("Performing setup. starting_player={}", starting_player);
    let setup_output = setup(&mut conn, starting_player, &DEFAULT_PIECE_SETUP)?;

    println!("{:?}", setup_output);

    Ok(())
}

fn connect_to_host(addr: String) -> Result<conn::ProtocolConnectionImpl> {
    let stream = std::net::TcpStream::connect(&addr)?;
    println!("Connected to {}", addr);
    conn::ProtocolConnectionImpl::new(stream)
}

fn host() -> Result<conn::ProtocolConnectionImpl> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    println!("Listening on {}", listener.local_addr()?);
    let (stream, addr) = listener.accept()?;
    println!("Connected to {}", addr);
    conn::ProtocolConnectionImpl::new(stream)
}

// pub fn perform_move<CS: CommitmentScheme>(
//     pieces: &HashMap<Position, Piece<CS>>,
//     origin: Position,
//     destination: Position,
// ) -> Result<MoveResult<CS>, PlayError> {
//     match (pieces.get(&origin), pieces.get(&destination)) {
//         (None, _) => Err(PlayError::NoPieceAtOrigin),
//         (Some(Piece::Enemy { .. }), _) => Err(PlayError::EnemyPieceMoved),
//         (
//             Some(Piece::Friendly {
//                 rank: Rank::Flag | Rank::Bomb,
//                 ..
//             }),
//             _,
//         ) => Err(PlayError::ImmobilePieceMoved),
//         (
//             Some(Piece::Friendly {
//                 rank,
//                 move_com,
//                 rank_com,
//             }),
//             None,
//         ) => {
//             // TODO
//             // let x = pieces.remove(&origin).ok_or(PlayError::NoPieceAtOrigin)?;
//             //
//             // match pieces.insert(destination, x) {
//             //     None => Ok(()),
//             //     Some(_) => Ok(()),
//             // }
//
//             Err(PlayError::ImmobilePieceMoved)
//         }
//     }
// }

#[rustfmt::skip]
pub const DEFAULT_PIECE_SETUP: [Rank; 40] = [
    Scout,      Miner,    Bomb,     Scout,      Miner,   Bomb,       Flag,  Bomb,       Miner,   Miner,
    Sergeant,   Bomb,     Sergeant, Major,      Colonel, Lieutenant, Bomb,  Lieutenant, Captain, Sergeant,
    Lieutenant, Sergeant, Bomb,     Spy,        General, Scout,      Major, Major,      Colonel, Scout,
    Captain,    Scout,    Scout,    Lieutenant, Scout,   Captain,    Miner, Marshall,   Scout,   Captain,
];

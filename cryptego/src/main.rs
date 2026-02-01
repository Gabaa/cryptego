mod conn;
mod eventhandler;
mod state;

use anyhow::{Context, Result};
use clap::Parser;
use cryptego_core::{
    model::Rank::{
        self, Bomb, Captain, Colonel, Flag, General, Lieutenant, Major, Marshall, Miner, Scout,
        Sergeant, Spy,
    },
    protocol::Protocol,
};
use eventhandler::GameEventHandler;
use ggez::{event, ContextBuilder};
use state::GameState;

#[derive(Parser, Debug)]
struct Args {
    /// Address of player to challenge
    #[arg(short, long)]
    addr: Option<String>,
}

fn main() -> Result<()> {
    // TODO: Move connection and setup into the game state/event handler.
    let args = Args::parse();

    let starting_player = args.addr.is_none();
    let mut conn = match args.addr {
        Some(addr) => connect_to_host(addr).context("connecting to host")?,
        None => host()?,
    };

    println!("Performing setup. starting_player={starting_player}");
    let mut protocol = Protocol::new(conn);
    let setup_output = protocol.setup(starting_player, &DEFAULT_PIECE_SETUP)?;

    let (mut ctx, event_loop) = ContextBuilder::new("cryptego", "Gabaa").build()?;

    let state = GameState::new(protocol, setup_output);
    let event_handler = GameEventHandler::new(state, &mut ctx);

    event::run(ctx, event_loop, event_handler);
}

fn connect_to_host(addr: String) -> Result<conn::ProtocolConnectionImpl, conn::ConnectionError> {
    let stream = std::net::TcpStream::connect(&addr)?;
    println!("Connected to {addr}");
    Ok(conn::ProtocolConnectionImpl::new(stream)?)
}

fn host() -> Result<conn::ProtocolConnectionImpl, conn::ConnectionError> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    println!("Listening on {}", listener.local_addr()?);
    let (stream, addr) = listener.accept()?;
    println!("Connected to {addr}");
    Ok(conn::ProtocolConnectionImpl::new(stream)?)
}

#[rustfmt::skip]
pub const DEFAULT_PIECE_SETUP: [Rank; 40] = [
    Scout,      Miner,    Bomb,     Scout,      Miner,   Bomb,       Flag,  Bomb,       Miner,   Miner,
    Sergeant,   Bomb,     Sergeant, Major,      Colonel, Lieutenant, Bomb,  Lieutenant, Captain, Sergeant,
    Lieutenant, Sergeant, Bomb,     Spy,        General, Scout,      Major, Major,      Colonel, Scout,
    Captain,    Scout,    Scout,    Lieutenant, Scout,   Captain,    Miner, Marshall,   Scout,   Captain,
];

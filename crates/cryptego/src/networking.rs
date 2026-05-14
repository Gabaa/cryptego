use std::{net::SocketAddr, sync::Arc};

use cryptego_core::{
    commit::pedersen::PedersenCommitment,
    game::{GameEngine, GameError},
    model::{GameContext, Move, Player},
    protocol::{Protocol, setup::SetupError},
    transport::TransportRecvError,
};
use tokio::{
    net::{TcpListener, TcpStream},
    runtime::Builder,
    sync::{
        RwLock,
        mpsc::{
            self,
            error::{SendError, TryRecvError},
        },
    },
};
use tracing::{error, info, warn};

use crate::{DEFAULT_PIECE_SETUP, transport::tcp::TcpTransport};

pub struct NetworkThreadHandler {
    tx_cmd: mpsc::Sender<Command>,
    rx_event: mpsc::Receiver<Event>,
}

impl NetworkThreadHandler {
    pub fn spawn_networking_thread() -> NetworkThreadHandler {
        let rt = Builder::new_current_thread().enable_all().build().unwrap();

        let (tx_cmd, rx_cmd) = mpsc::channel(16);
        let (tx_event, rx_event) = mpsc::channel(16);

        let _ = std::thread::spawn(move || rt.block_on(networking_thread(rx_cmd, tx_event)));

        NetworkThreadHandler { tx_cmd, rx_event }
    }

    pub fn push_command(&mut self, cmd: Command) -> Result<(), SendError<Command>> {
        self.tx_cmd.blocking_send(cmd)
    }

    pub fn next_event(&mut self) -> Option<Event> {
        match self.rx_event.try_recv() {
            Ok(event) => Some(event),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => panic!("networking thread disconnected, abort!"),
        }
    }
}

#[derive(Debug)]
pub enum Command {
    StartListening,
    Connect(String),
    Setup,
    Move(Move),
}

#[derive(Debug)]
pub enum Event {
    Listening(SocketAddr),
    ConnectedToPeer(SocketAddr),
    PeerDisconnected,
    ReadyToPlay(Arc<RwLock<GameContext<PedersenCommitment>>>),
    InvalidMove(GameError),
}

async fn networking_thread(
    mut rx_cmd: mpsc::Receiver<Command>,
    tx_event: mpsc::Sender<Event>,
) -> anyhow::Result<()> {
    loop {
        info!("Waiting for command.");

        // Wait for command to start listening or connect to peer.
        let (stream, remote_addr, is_starting_player) = match rx_cmd.recv().await {
            Some(Command::StartListening) => {
                // Start listening for connections.
                let listener = TcpListener::bind("127.0.0.1:0").await?;

                // Notify main thread that we have started listening.
                let addr = listener.local_addr()?;
                tx_event.send(Event::Listening(addr)).await?;

                match listener.accept().await {
                    Ok((stream, remote_addr)) => (stream, remote_addr, true),
                    Err(err) => todo!("error: {err}"),
                }
            }
            Some(Command::Connect(remote_addr)) => {
                // Connect to remote address.
                match TcpStream::connect(remote_addr).await {
                    Ok(stream) => {
                        let remote_addr = stream.peer_addr()?;
                        (stream, remote_addr, false)
                    }
                    Err(err) => todo!("error: {err}"),
                }
            }
            ev => todo!("expected StartListening or Connect, got {ev:?}"),
        };

        // Notify main thread that we have connected to a peer.
        tx_event.send(Event::ConnectedToPeer(remote_addr)).await?;

        let transport = TcpTransport::<PedersenCommitment>::new(stream)?;
        let mut protocol = Protocol::new(transport);

        // Wait for command to run setup.
        // TODO: Pass piece setup in command.
        match rx_cmd.recv().await {
            Some(Command::Setup) => {
                info!("Running setup.")
            }
            _ => todo!("expected Setup"),
        }

        let setup_output = match protocol
            .setup(is_starting_player, &DEFAULT_PIECE_SETUP)
            .await
        {
            Ok(setup_output) => setup_output,
            Err(SetupError::RecvError(TransportRecvError::PeerDisconnected)) => {
                info!("Peer disconnected. Restarting networking thread.");
                tx_event.send(Event::PeerDisconnected).await?;
                continue;
            }
            Err(err) => {
                error!("Setup failed. {err}");
                tx_event.send(Event::PeerDisconnected).await?;
                continue;
            }
        };

        let (game_ctx, commit_ctx) = setup_output.to_contexts();
        let game_ctx = Arc::new(RwLock::new(game_ctx));
        tx_event.send(Event::ReadyToPlay(game_ctx.clone())).await?;

        let mut game = GameEngine::new(protocol, commit_ctx);

        loop {
            let ctx = game_ctx.read().await;
            let player_in_turn = ctx.player_in_turn;
            drop(ctx);

            match player_in_turn {
                Player::Local => match rx_cmd.recv().await {
                    Some(Command::Move(mv)) => {
                        info!("Player made a move.");
                        let mut ctx = game_ctx.write().await;
                        if let Err(err) = game.move_piece(&mut ctx, mv).await {
                            warn!("Move failed. {err}");
                            tx_event.send(Event::InvalidMove(err)).await?;
                        };
                    }
                    _ => todo!("expected move"),
                },
                Player::Peer => {
                    info!("Waiting for peer to move.");
                    let ctx = game_ctx.read().await;
                    let mv = game.wait_for_peer_move(&ctx).await?;
                    drop(ctx);

                    let mut ctx = game_ctx.write().await;
                    if let Err(err) = game.move_piece(&mut ctx, mv).await {
                        warn!("Peer move failed. {err}");
                        tx_event.send(Event::InvalidMove(err)).await?;
                    }

                    info!("Peer move success!")
                }
            }
        }
    }
}

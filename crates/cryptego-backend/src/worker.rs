use std::sync::Arc;

use anyhow::Context;
use cryptego_core::{
    commit::pedersen::PedersenCommitment,
    game::{GameEngine, GameError},
    model::{GameContext, Move, PeerMove, Player, Rank},
    protocol::{Protocol, setup::SetupOutput},
    transport::{Transport, TransportConnector, TransportListener},
};
use iroh_tickets::{Ticket, endpoint::EndpointTicket};
use tokio::{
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

use crate::transport::iroh::{IrohTransport, IrohTransportConnector, IrohTransportListener};

pub struct WorkerHandle {
    tx_cmd: mpsc::Sender<Command>,
    rx_event: mpsc::Receiver<Event>,
}

impl WorkerHandle {
    pub fn spawn_worker() -> WorkerHandle {
        let rt = Builder::new_current_thread().enable_all().build().unwrap();

        let (tx_cmd, rx_cmd) = mpsc::channel(16);
        let (tx_event, rx_event) = mpsc::channel(16);

        let _ = std::thread::spawn(move || rt.block_on(worker_thread(rx_cmd, tx_event)));

        WorkerHandle { tx_cmd, rx_event }
    }

    pub fn push_command(&mut self, cmd: Command) -> Result<(), SendError<Command>> {
        self.tx_cmd.blocking_send(cmd)
    }

    pub fn next_event(&mut self) -> anyhow::Result<Option<Event>> {
        match self.rx_event.try_recv() {
            Ok(event) => Ok(Some(event)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(anyhow::anyhow!("Peer disconnected")),
        }
    }
}

#[derive(Debug)]
pub enum Command {
    StartListening,
    Connect(String),
    Disconnect,
    Setup([Rank; 40]),
    Move(Move),
    Concede,
}

#[derive(Debug)]
pub enum Event {
    Listening(String),
    ConnectedToPeer(String),
    FailedToConnectToPeer(String),
    PeerDisconnected,
    ReadyToPlay(Arc<RwLock<GameContext<PedersenCommitment>>>),
    InvalidMove(GameError),
    /// The game is finished. The winner can be checked in the GameContext.
    GameFinished,
    /// The worker thread has encountered an error and is resetting to the initial state.
    Reset,
}

type TransportImpl = IrohTransport<PedersenCommitment>;
type SharedGameContext = Arc<RwLock<GameContext<PedersenCommitment>>>;

enum WorkerLoopSignal {
    Continue,
    Break,
}

async fn worker_thread(mut rx_cmd: mpsc::Receiver<Command>, tx_event: mpsc::Sender<Event>) {
    loop {
        match handle_session(&mut rx_cmd, &tx_event).await {
            Ok(WorkerLoopSignal::Continue) => {
                info!("Session ended. Ready for next session.")
            }
            Ok(WorkerLoopSignal::Break) => {
                info!("Worker received break signal. Stopping.");
                return;
            }
            Err(err) => {
                error!("Worker encountered error: {err}");

                // Send a reset to the main thread. If it fails, the main thread is closed.
                if tx_event.send(Event::Reset).await.is_err() {
                    return;
                }
            }
        };
    }
}

async fn handle_session(
    rx_cmd: &mut mpsc::Receiver<Command>,
    tx_event: &mpsc::Sender<Event>,
) -> anyhow::Result<WorkerLoopSignal> {
    let (transport, is_starting_player) = match rx_cmd.recv().await {
        Some(Command::StartListening) => (accept_connection(tx_event).await?, true),
        Some(Command::Connect(remote_addr)) => (connect(tx_event, remote_addr).await?, false),
        Some(ev) => anyhow::bail!("Expected StartListening or Connect. Got {ev:?}."),
        None => return Ok(WorkerLoopSignal::Break),
    };

    let mut protocol = Protocol::new(transport);

    // Wait for command to run setup.
    let ranks = match rx_cmd.recv().await {
        Some(Command::Setup(ranks)) => ranks,
        Some(Command::Disconnect) => {
            protocol.shutdown().await?;
            return Ok(WorkerLoopSignal::Continue);
        }
        Some(ev) => anyhow::bail!("Expected Setup or Disconnect. Got {ev:?}."),
        None => return Ok(WorkerLoopSignal::Break),
    };
    let setup_output = perform_setup(tx_event, &mut protocol, is_starting_player, ranks).await?;

    let (game_ctx, commit_ctx) = setup_output.to_contexts();
    let game_ctx = Arc::new(RwLock::new(game_ctx));
    tx_event.send(Event::ReadyToPlay(game_ctx.clone())).await?;

    let mut game = GameEngine::new(protocol, commit_ctx);

    loop {
        let finished = play(rx_cmd, tx_event, &game_ctx, &mut game).await?;
        if finished {
            // Signal that the game is finished.
            tx_event.send(Event::GameFinished).await?;

            // Wait for command to disconnect.
            match rx_cmd.recv().await {
                Some(Command::Disconnect) => {
                    game.shutdown().await?;
                    return Ok(WorkerLoopSignal::Continue);
                }
                Some(ev) => {
                    anyhow::bail!("Expected Disconnect. Got {ev:?}.")
                }
                None => return Ok(WorkerLoopSignal::Break),
            }
        }
    }
}

async fn perform_setup(
    tx_event: &mpsc::Sender<Event>,
    protocol: &mut Protocol<PedersenCommitment, TransportImpl>,
    is_starting_player: bool,
    ranks: [Rank; 40],
) -> anyhow::Result<SetupOutput<PedersenCommitment>> {
    info!("Running setup.");

    let setup_output = match protocol.setup(is_starting_player, &ranks).await {
        Ok(setup_output) => setup_output,
        Err(err) => {
            error!("Setup failed. {err}");
            tx_event.send(Event::PeerDisconnected).await?;
            return Err(err).context("Failed to run setup.");
        }
    };

    Ok(setup_output)
}

async fn play(
    rx_cmd: &mut mpsc::Receiver<Command>,
    tx_event: &mpsc::Sender<Event>,
    game_ctx: &SharedGameContext,
    game: &mut GameEngine<PedersenCommitment, TransportImpl>,
) -> anyhow::Result<bool> {
    let ctx = game_ctx.read().await;
    let player_in_turn = ctx.player_in_turn;
    drop(ctx);

    match player_in_turn {
        Player::Local => {
            // TODO: Select to enable cancelling.
            match rx_cmd.recv().await {
                Some(Command::Move(mv)) => {
                    info!("Player made a move.");
                    let mut ctx = game_ctx.write().await;
                    if let Err(err) = game.move_piece(&mut ctx, mv).await {
                        warn!("Move failed. {err}");
                        tx_event.send(Event::InvalidMove(err)).await?;
                    };
                }
                Some(Command::Concede) => {
                    let mut ctx = game_ctx.write().await;
                    game.concede(&mut ctx).await.context("Failed to concede.")?;
                    info!("Local player conceded!");
                }
                Some(ev) => anyhow::bail!("Expected Move or Concede. Got {ev:?}."),
                None => {
                    anyhow::bail!("Command channel closed during game.");
                }
            }
        }
        Player::Peer => {
            // TODO: Select to enable cancelling.
            info!("Waiting for peer to move.");
            let ctx = game_ctx.read().await;
            let peer_move = game.receive_peer_move(&ctx).await?;
            drop(ctx);

            match peer_move {
                PeerMove::Move(mv) => {
                    let mut ctx = game_ctx.write().await;
                    if let Err(err) = game.move_piece(&mut ctx, mv).await {
                        warn!("Peer move failed. {err}");
                        tx_event.send(Event::InvalidMove(err)).await?;
                    } else {
                        info!("Peer move success!")
                    }
                }
                PeerMove::Concede => {
                    let mut ctx = game_ctx.write().await;
                    ctx.player_concedes(Player::Peer);
                    info!("Peer conceded!");
                }
            }
        }
    }

    let ctx = game_ctx.read().await;
    Ok(ctx.winner().is_some())
}

async fn accept_connection(tx_event: &mpsc::Sender<Event>) -> anyhow::Result<TransportImpl> {
    // Start listening for connections.
    let listener = IrohTransportListener::listen(()).await?;

    // Notify main thread that we have started listening.
    let addr = listener.listen_addr();
    tx_event.send(Event::Listening(addr)).await?;

    // Accept a connection.
    match listener.accept().await {
        Ok(transport) => {
            tx_event
                .send(Event::ConnectedToPeer(transport.peer_addr()))
                .await?;
            Ok(transport)
        }
        Err(err) => anyhow::bail!("error: {err}"),
    }
}

async fn connect(
    tx_event: &mpsc::Sender<Event>,
    remote_addr: String,
) -> anyhow::Result<TransportImpl> {
    let ticket = EndpointTicket::decode_string(&remote_addr).unwrap();
    let tc = IrohTransportConnector::new(ticket)?;

    // Connect to remote address.
    match tc.connect().await {
        Ok(transport) => {
            // Notify main thread that we have connected to a peer.
            tx_event
                .send(Event::ConnectedToPeer(transport.peer_addr()))
                .await?;

            Ok(transport)
        }
        Err(err) => {
            warn!("Failed to connect to peer: {}", err);

            tx_event
                .send(Event::FailedToConnectToPeer(remote_addr))
                .await?;

            anyhow::bail!("Failed {}", err)
        }
    }
}

use std::sync::Arc;

use cryptego_core::{
    commit::pedersen::PedersenCommitment,
    game::{GameEngine, GameError},
    model::{GameContext, Move, PeerMove, Player},
    protocol::{Protocol, setup::SetupError},
    transport::{Transport, TransportConnector, TransportListener, TransportRecvError},
};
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

use crate::{
    DEFAULT_PIECE_SETUP,
    transport::tcp::{TcpTransport, TcpTransportConnector, TcpTransportListener},
};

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
    Setup,
    Move(Move),
}

#[derive(Debug)]
pub enum Event {
    Listening(String),
    ConnectedToPeer(String),
    FailedToConnectToPeer(String),
    PeerDisconnected,
    ReadyToPlay(Arc<RwLock<GameContext<PedersenCommitment>>>),
    InvalidMove(GameError),
}

async fn worker_thread(mut rx_cmd: mpsc::Receiver<Command>, tx_event: mpsc::Sender<Event>) {
    let mut worker_state = WorkerState::Idle;

    loop {
        worker_state = match worker_state.work(&mut rx_cmd, &tx_event).await {
            Ok(worker_state) => worker_state,
            Err(err) => {
                error!("Worker stopping. {err}");
                return;
            }
        };
    }
}

#[expect(clippy::large_enum_variant)]
#[derive(Debug)]
pub enum WorkerState {
    Idle,
    Listening {
        listener: TcpTransportListener<PedersenCommitment>,
    },
    Connected {
        transport: TcpTransport<PedersenCommitment>,
        is_starting_player: bool,
    },
    Playing {
        game_ctx: Arc<RwLock<GameContext<PedersenCommitment>>>,
        game: Box<GameEngine<PedersenCommitment, TcpTransport<PedersenCommitment>>>,
    },
}

impl WorkerState {
    async fn work(
        self,
        rx_cmd: &mut mpsc::Receiver<Command>,
        tx_event: &mpsc::Sender<Event>,
    ) -> anyhow::Result<Self> {
        match self {
            WorkerState::Idle => match rx_cmd.recv().await {
                Some(Command::StartListening) => start_listening(tx_event).await,
                Some(Command::Connect(remote_addr)) => connect(tx_event, remote_addr).await,
                ev => todo!("expected StartListening or Connect, got {ev:?}"),
            },
            WorkerState::Listening { listener } => match listener.accept().await {
                Ok(transport) => {
                    tx_event
                        .send(Event::ConnectedToPeer(transport.peer_addr()))
                        .await?;
                    Ok(WorkerState::Connected {
                        transport,
                        is_starting_player: true,
                    })
                }
                Err(err) => todo!("error: {err}"),
            },
            WorkerState::Connected {
                transport,
                is_starting_player,
            } => {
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
                        info!("Peer disconnected. Restarting worker thread.");
                        tx_event.send(Event::PeerDisconnected).await?;
                        return Ok(WorkerState::Idle);
                    }
                    Err(err) => {
                        error!("Setup failed. {err}");
                        tx_event.send(Event::PeerDisconnected).await?;
                        return Ok(WorkerState::Idle);
                    }
                };

                let (game_ctx, commit_ctx) = setup_output.to_contexts();
                let game_ctx = Arc::new(RwLock::new(game_ctx));
                tx_event.send(Event::ReadyToPlay(game_ctx.clone())).await?;

                let game = Box::new(GameEngine::new(protocol, commit_ctx));

                Ok(WorkerState::Playing { game, game_ctx })
            }
            WorkerState::Playing { mut game, game_ctx } => {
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
                            Some(_) => todo!("expected move"),
                            None => {
                                anyhow::bail!("Command channel closed.");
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

                Ok(WorkerState::Playing { game_ctx, game })
            }
        }
    }
}

async fn start_listening(tx_event: &mpsc::Sender<Event>) -> anyhow::Result<WorkerState> {
    // Start listening for connections.
    let listener = TcpTransportListener::listen("0.0.0.0:0").await?;

    // Notify main thread that we have started listening.
    let addr = listener.listen_addr();
    tx_event.send(Event::Listening(addr)).await?;

    // Change state.
    Ok(WorkerState::Listening { listener })
}

async fn connect(
    tx_event: &mpsc::Sender<Event>,
    remote_addr: String,
) -> anyhow::Result<WorkerState> {
    let tc = TcpTransportConnector::new(&remote_addr);

    // Connect to remote address.
    match tc.connect().await {
        Ok(transport) => {
            // Notify main thread that we have connected to a peer.
            tx_event
                .send(Event::ConnectedToPeer(transport.peer_addr()))
                .await?;

            Ok(WorkerState::Connected {
                transport,
                is_starting_player: false,
            })
        }
        Err(err) => {
            warn!("Failed to connect to peer: {}", err);

            tx_event
                .send(Event::FailedToConnectToPeer(remote_addr))
                .await?;

            Ok(WorkerState::Idle)
        }
    }
}

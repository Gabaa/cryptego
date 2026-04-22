mod networking;
mod widgets;

use cryptego_commit::pedersen::PedersenCommitment;
use cryptego_core::{
    game::GameEngine,
    model::Rank::{
        self, Bomb, Captain, Colonel, Flag, General, Lieutenant, Major, Marshall, Miner, Scout,
        Sergeant, Spy,
    },
};
use cryptego_transport::TcpTransport;
use eframe::egui;
use egui_toast::{Toast, ToastKind, ToastOptions, Toasts};
use tracing::{debug, info};

use crate::{
    networking::{Command, Event, NetworkThreadHandler},
    widgets::Board,
};

fn main() -> anyhow::Result<()> {
    let subscriber = tracing_subscriber::FmtSubscriber::new();
    tracing::subscriber::set_global_default(subscriber)?;

    // TODO: add stats behind an Arc<RwLock<Stats>>.

    let native_options = eframe::NativeOptions {
        run_and_return: false,
        ..Default::default()
    };

    Ok(eframe::run_native(
        "Cryptego",
        native_options,
        Box::new(|cc| {
            let nth = NetworkThreadHandler::spawn_networking_thread();
            let app = CryptegoApp::new(cc, nth);

            Ok(Box::new(app))
        }),
    )?)
}

struct CryptegoApp {
    state: AppState,
    network_thread_handler: NetworkThreadHandler,
}

enum AppState {
    Initial,
    // Hosting
    Host,
    HostListening {
        listen_addr: Option<String>,
    },
    // Joining
    Join {
        addr: String,
    },
    // Connecting to peer
    Connecting,
    // Connected, ready for setup.
    Connected,
    // Setup completed, ready for play.
    #[expect(dead_code)]
    Play {
        game_engine: Box<GameEngine<PedersenCommitment, TcpTransport<PedersenCommitment>>>,
    },
    #[cfg(feature = "debug_client")]
    Debug {
        game_engine: GameEngine<debug_client::FakeCommit, debug_client::FakeTransport>,
    },
}

impl CryptegoApp {
    fn new(
        _cc: &eframe::CreationContext,
        network_thread_handler: NetworkThreadHandler,
    ) -> CryptegoApp {
        CryptegoApp {
            state: AppState::Initial,
            network_thread_handler,
        }
    }
}

impl eframe::App for CryptegoApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut toasts = Toasts::new()
            .anchor(egui::Align2::CENTER_TOP, (0.0, 10.0)) // 10 units from the bottom right corner
            .direction(egui::Direction::TopDown);

        match &mut self.state {
            AppState::Initial => {
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.heading("Cryptego!");
                        ui.label("Stratego, but with crypto!");

                        ui.separator();

                        if ui.selectable_label(false, "Host").clicked() {
                            self.state = AppState::Host
                        }

                        if ui.selectable_label(false, "Join").clicked() {
                            self.state = AppState::Join {
                                addr: String::new(),
                            }
                        }

                        #[cfg(feature = "debug_client")]
                        if ui.selectable_label(false, "Debug").clicked() {
                            self.state = AppState::Debug {
                                game_engine: debug_client::make_game_engine(),
                            };
                        }

                        if ui.selectable_label(false, "Quit").clicked() {
                            ui.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                });
            }
            AppState::Host => {
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    ui.heading("Hosting");
                    if ui.button("Host").clicked() {
                        self.network_thread_handler
                            .push_command(Command::StartListening)
                            .unwrap();
                        self.state = AppState::HostListening { listen_addr: None };
                    }
                    if ui.button("Back").clicked() {
                        self.state = AppState::Initial;
                    }
                });
            }
            AppState::HostListening { ref listen_addr } => {
                let response = egui::CentralPanel::default().show_inside(ui, |ui| {
                    match listen_addr {
                        None => {
                            ui.heading("Listening...");
                        }
                        Some(addr) => {
                            ui.horizontal(|ui| {
                                ui.heading(format!("Listening on {}...", addr));
                                if ui.button("Copy").clicked() {
                                    ui.copy_text(addr.to_string());
                                    toasts.add(Toast {
                                        kind: ToastKind::Info,
                                        text: "Copied address to clipboard.".into(),
                                        options: ToastOptions::default()
                                            .duration_in_seconds(2.0)
                                            .show_progress(true),
                                        ..Default::default()
                                    });
                                }
                            });
                        }
                    }

                    if ui.button("Back").clicked() {
                        return Some(AppState::Host);
                    }

                    None
                });

                if let Some(state) = response.inner {
                    self.state = state;
                }

                // match listener.accept() {
                //     Ok((stream, _addr)) => {
                //         stream.set_nonblocking(false).unwrap();
                //         let transport = TcpTransport::new(stream).unwrap();
                //         self.state = AppState::Connected {
                //             protocol: Protocol::new(transport),
                //             starting_player: true,
                //         };
                //     }
                //     Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                //         // TODO: do not unwrap
                //         let addr = listener.local_addr().unwrap();
                //     }
                //     Err(e) => panic!("io error: {e}"),
                // };
            }
            AppState::Join { addr } => {
                let response = egui::CentralPanel::default().show_inside(ui, |ui| {
                    // TODO: do not unwrap
                    ui.heading("Joining!");
                    ui.text_edit_singleline(addr);
                    if ui.button("Join").clicked() {
                        self.network_thread_handler
                            .push_command(Command::Connect(addr.to_owned()))
                            .unwrap();
                        return Some(AppState::Connecting);
                    }
                    if ui.button("Back").clicked() {
                        return Some(AppState::Initial);
                    }

                    None
                });

                if let Some(state) = response.inner {
                    self.state = state;
                }
            }
            AppState::Connecting => {
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.heading("Connecting...");
                    });
                });
            }
            AppState::Connected => {
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    // TODO: do not unwrap
                    ui.heading("Connected!");

                    if ui.button("Setup").clicked() {
                        self.network_thread_handler
                            .push_command(Command::Setup)
                            .unwrap();
                    }

                    if ui.button("Quit").clicked() {
                        ui.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            }
            AppState::Play { game_engine, .. } => {
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    Board::new("board", game_engine).show(ui, &mut toasts);
                });
            }
            #[cfg(feature = "debug_client")]
            AppState::Debug { game_engine } => {
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    Board::new("board_debug", game_engine).show(ui, &mut toasts);
                });
            }
        }

        toasts.show(ui);
    }

    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(event) = self.network_thread_handler.next_event() {
            debug!("Event: {event:?}");

            match &mut self.state {
                AppState::Initial => todo!(),
                AppState::Host => todo!(),
                AppState::HostListening { listen_addr } => match event {
                    Event::Listening(addr) => {
                        *listen_addr = Some(format!("{}", addr));
                    }
                    Event::ConnectedToPeer(remote_addr) => {
                        info!("Peer {} connected.", remote_addr);
                        self.state = AppState::Connected;
                    }
                    _ => (),
                },
                AppState::Join { .. } => todo!(),
                AppState::Connecting => {
                    let Event::ConnectedToPeer(addr) = event else {
                        panic!("expected to connect to peer");
                    };

                    info!("connected to peer {addr}");

                    self.state = AppState::Connected;
                }
                AppState::Connected => {
                    match event {
                        Event::PeerDisconnected => {
                            self.state = AppState::Initial;
                        }
                        Event::ReadyToPlay(_setup_output) => {
                            // self.state = AppState::Play {
                            //     game_engine: Box::new(GameEngine::new(setup_output)),
                            // }
                            todo!("Setup is done!");
                        }
                        _ => panic!("expected to be ready to play, was {event:?}"),
                    }
                }
                AppState::Play { .. } => todo!(),
                #[cfg(feature = "debug_client")]
                AppState::Debug { .. } => todo!(),
            }
        }
    }
}

#[rustfmt::skip]
pub const DEFAULT_PIECE_SETUP: [Rank; 40] = [
    Scout,      Miner,    Bomb,     Scout,      Miner,   Bomb,       Flag,  Bomb,       Miner,   Miner,
    Sergeant,   Bomb,     Sergeant, Major,      Colonel, Lieutenant, Bomb,  Lieutenant, Captain, Sergeant,
    Lieutenant, Sergeant, Bomb,     Spy,        General, Scout,      Major, Major,      Colonel, Scout,
    Captain,    Scout,    Scout,    Lieutenant, Scout,   Captain,    Miner, Marshall,   Scout,   Captain,
];

#[cfg(feature = "debug_client")]
mod debug_client {
    use std::{collections::HashMap, ops::Add};

    use async_trait::async_trait;
    use cryptego_commit::{AdditiveCommitmentScheme, CommitmentScheme};
    use cryptego_core::{
        game::GameEngine,
        model::{KnownCommitment, Piece, Position},
        protocol::{setup::SetupOutput, Protocol},
        transport::{Message, Transport, TransportRecvError, TransportSendError},
    };
    use serde::{Deserialize, Serialize};

    use crate::DEFAULT_PIECE_SETUP;

    pub fn make_game_engine() -> GameEngine<FakeCommit, FakeTransport> {
        let mut piece_map = HashMap::new();

        for (i, rank) in DEFAULT_PIECE_SETUP.into_iter().enumerate() {
            let rank_value = rank as u32;
            let move_value = rank.can_move() as u32;
            let friendly_piece = Piece::new_friendly(
                rank,
                KnownCommitment::<FakeCommit>::new(Value(move_value), (), move_value),
                KnownCommitment::<FakeCommit>::new(Value(rank_value), (), rank_value),
            );
            let position = Position(i % 10, i / 10);
            piece_map.insert(position, friendly_piece);
        }

        GameEngine::<FakeCommit, FakeTransport>::new(
            Protocol::new(FakeTransport {}),
            SetupOutput {
                pp_own: (),
                pp_peer: (),
                piece_map,
                is_starting_player: true,
            },
        )
    }

    #[derive(Default, Debug)]
    pub struct FakeCommit;

    impl CommitmentScheme for FakeCommit {
        type Randomness = ();

        type Commitment = u32;

        type Value = Value;

        type PublicParameters = ();

        fn generate_public_parameters(_security_parameter: usize) -> Self::PublicParameters {}

        fn check_public_parameters(_pp: &Self::PublicParameters) -> bool {
            true
        }

        fn commit_with_randomness(
            _pp: &Self::PublicParameters,
            value: &Self::Value,
            _randomness: &Self::Randomness,
        ) -> Self::Commitment {
            value.0
        }

        fn commit(
            _pp: &Self::PublicParameters,
            value: &Self::Value,
        ) -> (Self::Commitment, Self::Randomness) {
            (value.0, ())
        }
    }

    impl AdditiveCommitmentScheme for FakeCommit {
        fn add_values(
            _pp: &Self::PublicParameters,
            v1: &Self::Value,
            v2: &Self::Value,
        ) -> Self::Value {
            Value(v1.0 + v2.0)
        }

        fn add_randomness(
            _pp: &Self::PublicParameters,
            _r1: &Self::Randomness,
            _r2: &Self::Randomness,
        ) -> Self::Randomness {
        }

        fn add_commitments(
            _pp: &Self::PublicParameters,
            c: &Self::Commitment,
            d: &Self::Commitment,
        ) -> Self::Commitment {
            c + d
        }
    }

    #[derive(Debug, Clone, Copy, Deserialize, Serialize, Hash, PartialEq, Eq)]
    pub struct Value(u32);

    impl Add for Value {
        type Output = Value;

        fn add(self, rhs: Self) -> Self::Output {
            Value(self.0 + rhs.0)
        }
    }

    impl From<bool> for Value {
        fn from(value: bool) -> Self {
            Value(value as u32)
        }
    }

    impl From<u32> for Value {
        fn from(value: u32) -> Self {
            Value(value)
        }
    }

    impl From<Value> for bool {
        fn from(value: Value) -> bool {
            match value.0 {
                0 => false,
                1 => true,
                _ => panic!("aaah"),
            }
        }
    }

    impl From<Value> for u32 {
        fn from(value: Value) -> Self {
            value.0
        }
    }

    pub struct FakeTransport {}

    #[async_trait]
    impl<CS: CommitmentScheme> Transport<CS> for FakeTransport {
        async fn recv(&mut self) -> Result<Message<CS>, TransportRecvError> {
            todo!()
        }

        async fn send(&mut self, _message: Message<CS>) -> Result<(), TransportSendError> {
            todo!()
        }
    }
}

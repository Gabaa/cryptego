mod widgets;

use std::{
    collections::{HashMap, VecDeque},
    fmt::{Debug, Formatter, Result},
    sync::Arc,
};

use cryptego_backend::worker::{Command, Event, WorkerHandle};
use cryptego_core::{
    commit::pedersen::PedersenCommitment,
    model::{
        GameContext, Player, Position,
        Rank::{
            self, Bomb, Captain, Colonel, Flag, General, Lieutenant, Major, Marshall, Miner, Scout,
            Sergeant, Spy,
        },
    },
};
use eframe::egui::{self, Align2};
use egui_toast::{Toast, ToastKind, ToastOptions, Toasts};
use tokio::sync::RwLock;
use tracing::{debug, error, info};

use crate::widgets::{Board, SetupBoard};

fn main() -> anyhow::Result<()> {
    let subscriber = tracing_subscriber::FmtSubscriber::new();
    tracing::subscriber::set_global_default(subscriber)?;

    info!("Starting application!");

    let native_options = eframe::NativeOptions {
        run_and_return: true,
        ..Default::default()
    };

    eframe::run_native(
        "Cryptego",
        native_options,
        Box::new(|cc| {
            let nth = WorkerHandle::spawn_worker();
            let app = CryptegoApp::new(cc, nth);

            Ok(Box::new(app))
        }),
    )?;

    info!("Shutting down.");

    Ok(())
}

struct CryptegoApp {
    state: AppState,
    pending_toasts: VecDeque<Toast>,
    worker: WorkerHandle,
}

enum AppState {
    Initial,
    // Hosting
    Host,
    // Accepting connections.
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
    Connected {
        pieces: HashMap<Position, Rank>,
    },
    // Connected, ready for setup.
    RunningSetup,
    // Setup completed, ready for play.
    Play {
        game_ctx: Arc<RwLock<GameContext<PedersenCommitment>>>,
        return_to_main_menu: bool,
    },
}

impl Debug for AppState {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::Initial => write!(f, "Initial"),
            Self::Host => write!(f, "Host"),
            Self::HostListening { .. } => write!(f, "HostListening"),
            Self::Join { .. } => write!(f, "Join"),
            Self::Connecting => write!(f, "Connecting"),
            Self::Connected { .. } => write!(f, "Connected"),
            Self::RunningSetup => write!(f, "RunningSetup"),
            Self::Play { .. } => write!(f, "Play"),
        }
    }
}

impl CryptegoApp {
    fn new(_cc: &eframe::CreationContext, worker: WorkerHandle) -> CryptegoApp {
        CryptegoApp {
            state: AppState::Initial,
            pending_toasts: VecDeque::new(),
            worker,
        }
    }
}

impl eframe::App for CryptegoApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut toasts = Toasts::new()
            .anchor(egui::Align2::CENTER_TOP, (0.0, 10.0)) // 10 units from the bottom right corner
            .direction(egui::Direction::TopDown);

        while let Some(toast) = self.pending_toasts.pop_front() {
            toasts.add(toast);
        }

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

                        if ui.selectable_label(false, "Quit").clicked() {
                            ui.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                });
            }
            AppState::Host => {
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.heading("Hosting");
                        if ui.button("Host").clicked() {
                            self.worker.push_command(Command::StartListening).unwrap();
                            self.state = AppState::HostListening { listen_addr: None };
                        }
                        if ui.button("Back").clicked() {
                            self.state = AppState::Initial;
                        }
                    })
                });
            }
            AppState::HostListening { listen_addr } => {
                let response = egui::CentralPanel::default().show_inside(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        match listen_addr {
                            None => {
                                ui.heading("Listening...");
                            }
                            Some(addr) => {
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
                            }
                        }

                        if ui.button("Back").clicked() {
                            return Some(AppState::Host);
                        }

                        ui.centered_and_justified(|ui| {
                            ui.take_available_space();
                            ui.spinner();
                        });

                        None
                    })
                });

                if let Some(state) = response.inner.inner {
                    self.state = state;
                }
            }
            AppState::Join { addr } => {
                let response = egui::CentralPanel::default().show_inside(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.heading("Joining!");
                        ui.text_edit_singleline(addr);
                        if ui.button("Join").clicked() {
                            self.worker
                                .push_command(Command::Connect(addr.to_owned()))
                                .unwrap();
                            return Some(AppState::Connecting);
                        }
                        if ui.button("Back").clicked() {
                            return Some(AppState::Initial);
                        }

                        None
                    })
                });

                if let Some(state) = response.inner.inner {
                    self.state = state;
                }
            }
            AppState::Connecting => {
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.heading("Connecting...");

                        ui.centered_and_justified(|ui| {
                            ui.take_available_space();
                            ui.spinner();
                        });
                    });
                });
            }
            AppState::Connected { pieces } => {
                let response = egui::CentralPanel::default().show_inside(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.heading("Connected!");

                        if ui.button("Setup").clicked() {
                            let mut ranks = [Rank::Flag; 40];
                            for row in 0..4 {
                                for col in 0..10 {
                                    let pos = Position(row, col);
                                    ranks[10 * row + col] = pieces[&pos];
                                }
                            }

                            self.worker.push_command(Command::Setup(ranks)).unwrap();
                            return Some(AppState::RunningSetup);
                        }

                        if ui.button("Disconnect").clicked() {
                            self.worker.push_command(Command::Disconnect).unwrap();
                            return Some(AppState::Initial);
                        }

                        if ui.button("Apply default setup").clicked() {
                            *pieces = DEFAULT_PIECE_SETUP
                                .into_iter()
                                .enumerate()
                                .map(|(i, r)| (Position(i / 10, i % 10), r))
                                .collect()
                        }

                        ui.separator();

                        // Prepare pieces.
                        ui.add(SetupBoard::new(pieces));

                        None
                    })
                });

                if let Some(state) = response.inner.inner {
                    self.state = state;
                }
            }
            AppState::RunningSetup => {
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    ui.vertical_centered_justified(|ui| {
                        ui.heading("Running setup...");
                    });

                    ui.centered_and_justified(|ui| {
                        ui.take_available_space();
                        ui.spinner();
                    });
                });
            }
            AppState::Play {
                game_ctx,
                return_to_main_menu,
            } => {
                let game_ctx = game_ctx.blocking_read();

                if let Some(winner) = game_ctx.winner() {
                    egui::containers::Window::new("Game Over!")
                        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                        .collapsible(false)
                        .show(ui, |ui| {
                            ui.label(match winner {
                                Player::Local => "You won!",
                                Player::Peer => "You lost!",
                            });

                            if ui.button("Return to main menu").clicked() {
                                self.worker.push_command(Command::Disconnect).unwrap();
                                *return_to_main_menu = true;
                            }
                        });
                }

                egui::containers::Panel::right("right_panel").show_inside(ui, |ui| {
                    ui.heading(format!("Player in turn: {}", game_ctx.player_in_turn));
                    ui.add_enabled_ui(game_ctx.player_in_turn == Player::Local, |ui| {
                        if ui.button("Concede").clicked() {
                            self.worker.push_command(Command::Concede).unwrap();
                        }
                    });
                });

                egui::CentralPanel::default().show_inside(ui, |ui| {
                    Board::new("board", &game_ctx, &mut self.worker).show(ui);
                });
            }
        }

        toasts.show(ui);

        // Keep repainting to update constantly.
        ui.request_repaint();
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let AppState::Play {
            return_to_main_menu: true,
            ..
        } = self.state
        {
            info!("Returning to main menu.");
            self.state = AppState::Initial;
        }

        match self.worker.next_event() {
            Ok(Some(Event::Reset)) => {
                // Worker reset. We need to reset too.
                self.state = AppState::Initial;
            }
            Ok(Some(event)) => {
                debug!("Event: {event:?}");

                match &mut self.state {
                    AppState::HostListening { listen_addr } => match event {
                        Event::Listening(addr) => {
                            *listen_addr = Some(addr.to_string());
                        }
                        Event::ConnectedToPeer(remote_addr) => {
                            info!("Peer {} connected.", remote_addr);
                            self.state = AppState::Connected {
                                pieces: HashMap::new(),
                            };
                        }
                        _ => (),
                    },
                    AppState::Connecting => match event {
                        Event::ConnectedToPeer(addr) => {
                            info!("connected to peer {addr}");
                            self.state = AppState::Connected {
                                pieces: HashMap::new(),
                            };
                        }
                        Event::FailedToConnectToPeer(addr) => {
                            self.pending_toasts.push_back(Toast {
                                kind: ToastKind::Warning,
                                text: format!("Failed to connect to address '{addr}'.").into(),
                                options: ToastOptions::default()
                                    .duration_in_seconds(2.0)
                                    .show_progress(true),
                                ..Default::default()
                            });
                            self.state = AppState::Join { addr };
                        }
                        _ => panic!("expected to connect to peer"),
                    },
                    AppState::Connected { .. } => match event {
                        Event::PeerDisconnected => {
                            self.state = AppState::Initial;
                        }
                        _ => panic!("Unhandled event: {event:?}"),
                    },
                    AppState::RunningSetup => match event {
                        Event::PeerDisconnected => {
                            self.state = AppState::Initial;
                        }
                        Event::ReadyToPlay(game_ctx) => {
                            self.state = AppState::Play {
                                game_ctx,
                                return_to_main_menu: false,
                            };
                        }
                        _ => panic!("expected to be ready to play, was {event:?}"),
                    },
                    AppState::Play { .. } => match event {
                        Event::PeerDisconnected => {
                            self.state = AppState::Initial;
                        }
                        Event::InvalidMove(game_error) => self.pending_toasts.push_back(Toast {
                            kind: ToastKind::Warning,
                            text: game_error.to_string().into(),
                            options: ToastOptions::default()
                                .duration_in_seconds(2.0)
                                .show_progress(true),
                            ..Default::default()
                        }),
                        Event::GameFinished => {}
                        ev => todo!("Unhandled event: {ev:?}"),
                    },
                    state => {
                        panic!("Unexpected event {event:?} in state {state:?}")
                    }
                }
            }
            Err(err) => {
                error!("Failed to get next event: {err}");
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            _ => (),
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

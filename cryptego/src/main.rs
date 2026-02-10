mod transport;
mod widgets;

use std::{io, mem::swap, net::TcpListener};

use cryptego_commit::pedersen::PedersenCommitment;
use cryptego_core::{
    game::GameState,
    model::Rank::{
        self, Bomb, Captain, Colonel, Flag, General, Lieutenant, Major, Marshall, Miner, Scout,
        Sergeant, Spy,
    },
    protocol::Protocol,
};
use eframe::egui;

use crate::{transport::CborTcpTransport, widgets::Board};

fn main() -> Result<(), eframe::Error> {
    // TODO: add networking thread with channels

    // TODO: add stats behind an Arc<RwLock<Stats>>.

    let native_options = eframe::NativeOptions {
        run_and_return: false,
        ..Default::default()
    };
    eframe::run_native(
        "Cryptego",
        native_options,
        Box::new(|cc| Ok(Box::new(CryptegoApp::new(cc)))),
    )
}

struct CryptegoApp {
    state: AppState,
}

impl CryptegoApp {
    fn new(_cc: &eframe::CreationContext) -> CryptegoApp {
        CryptegoApp {
            state: AppState::Initial,
        }
    }
}

impl eframe::App for CryptegoApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        match &mut self.state {
            AppState::Initial => {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.heading("Hello, World!");
                    if ui.button("Host").clicked() {
                        self.state = AppState::Host {}
                    }
                    if ui.button("Join").clicked() {
                        self.state = AppState::Join {
                            addr: String::new(),
                        }
                    }

                    #[cfg(debug_assertions)]
                    if ui.button("Debug").clicked() {
                        self.state = AppState::Debug;
                    }

                    if ui.button("Quit").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            }
            AppState::Host { .. } => {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.heading("Hosting");
                    if ui.button("Host").clicked() {
                        // TODO: do not unwrap
                        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
                        listener.set_nonblocking(true).unwrap();

                        self.state = AppState::HostListening { listener }
                    }
                    if ui.button("Back").clicked() {
                        self.state = AppState::Initial;
                    }
                });
            }
            AppState::HostListening { ref listener } => {
                match listener.accept() {
                    Ok((stream, _addr)) => {
                        stream.set_nonblocking(false).unwrap();
                        let transport = CborTcpTransport::new(stream).unwrap();
                        self.state = AppState::Connected {
                            protocol: Protocol::new(transport),
                            starting_player: true,
                        };
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        // TODO: do not unwrap
                        let addr = listener.local_addr().unwrap();
                        egui::CentralPanel::default().show(ctx, |ui| {
                            ui.heading(format!("Listening on {}...", addr));
                            if ui.button("Back").clicked() {
                                self.state = AppState::Host {};
                            }
                        });
                    }
                    Err(e) => panic!("io error: {e}"),
                };
            }
            AppState::Join { addr } => {
                let response = egui::CentralPanel::default().show(ctx, |ui| {
                    // TODO: do not unwrap
                    ui.heading("Joining!");
                    ui.text_edit_singleline(addr);
                    if ui.button("Join").clicked() {
                        let stream = std::net::TcpStream::connect(&*addr).unwrap();
                        stream.set_nonblocking(false).unwrap();
                        let transport = CborTcpTransport::new(stream).unwrap();
                        return Some(AppState::Connected {
                            protocol: Protocol::new(transport),
                            starting_player: false,
                        });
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
            AppState::Connected {
                protocol,
                starting_player,
            } => {
                let response = egui::CentralPanel::default().show(ctx, |ui| {
                    // TODO: do not unwrap
                    ui.heading("Connected!");

                    if ui.button("Setup").clicked() {
                        let setup_output = protocol
                            .setup(*starting_player, &DEFAULT_PIECE_SETUP)
                            .unwrap();
                        let game_state = Box::new(GameState::from_setup_output(setup_output));
                        return Some(|protocol| AppState::Play {
                            protocol,
                            game_state,
                        });
                    }

                    if ui.button("Quit").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }

                    None
                });

                if let Some(f) = response.inner {
                    let mut state = AppState::Initial;
                    swap(&mut state, &mut self.state);

                    let AppState::Connected { protocol, .. } = state else {
                        unreachable!()
                    };

                    self.state = f(protocol);
                }
            }
            AppState::Play { .. } => {
                egui::CentralPanel::default().show(ctx, |ui| {
                    Board::new().show(ui);
                });
            }
            #[cfg(debug_assertions)]
            AppState::Debug => {
                egui::CentralPanel::default().show(ctx, |ui| {
                    Board::new().show(ui);
                });
            }
        }
    }
}

enum AppState {
    Initial,
    // Hosting
    Host {},
    HostListening {
        listener: TcpListener,
    },
    // Joining
    Join {
        addr: String,
    },
    // Connected, ready for setup.
    Connected {
        protocol: Protocol<PedersenCommitment, CborTcpTransport>,
        starting_player: bool,
    },
    // Setup completed, ready for play.
    Play {
        protocol: Protocol<PedersenCommitment, CborTcpTransport>,
        game_state: Box<GameState<PedersenCommitment>>,
    },
    #[cfg(debug_assertions)]
    Debug,
}

#[rustfmt::skip]
pub const DEFAULT_PIECE_SETUP: [Rank; 40] = [
    Scout,      Miner,    Bomb,     Scout,      Miner,   Bomb,       Flag,  Bomb,       Miner,   Miner,
    Sergeant,   Bomb,     Sergeant, Major,      Colonel, Lieutenant, Bomb,  Lieutenant, Captain, Sergeant,
    Lieutenant, Sergeant, Bomb,     Spy,        General, Scout,      Major, Major,      Colonel, Scout,
    Captain,    Scout,    Scout,    Lieutenant, Scout,   Captain,    Miner, Marshall,   Scout,   Captain,
];

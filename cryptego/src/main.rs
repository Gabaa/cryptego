mod transport;

use std::{
    io,
    net::{TcpListener, TcpStream},
};

use cryptego_core::{
    model::Rank::{
        self, Bomb, Captain, Colonel, Flag, General, Lieutenant, Major, Marshall, Miner, Scout,
        Sergeant, Spy,
    },
    protocol::Protocol,
};
use eframe::egui;

use crate::transport::CborTcpTransport;

fn main() -> Result<(), eframe::Error> {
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

enum CryptegoApp {
    Initial,
    // Hosting
    Host {},
    HostListening { listener: TcpListener },
    // Joining
    Join { addr: String },
    // Connected, ready for setup.
    Connected { stream: TcpStream },
    // Setup completed, ready for play.
    Play {},
}

impl CryptegoApp {
    fn new(_cc: &eframe::CreationContext) -> CryptegoApp {
        CryptegoApp::Initial
    }
}

impl eframe::App for CryptegoApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        match self {
            CryptegoApp::Initial => {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.heading("Hello, World!");
                    if ui.button("Host").clicked() {
                        *self = CryptegoApp::Host {}
                    }
                    if ui.button("Join").clicked() {
                        *self = CryptegoApp::Join {
                            addr: String::new(),
                        }
                    }
                    if ui.button("Quit").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            }
            CryptegoApp::Host { .. } => {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.heading("Hosting");
                    if ui.button("Host").clicked() {
                        // TODO: do not unwrap
                        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
                        listener.set_nonblocking(true).unwrap();

                        *self = CryptegoApp::HostListening { listener }
                    }
                    if ui.button("Back").clicked() {
                        *self = CryptegoApp::Initial;
                    }
                });
            }
            CryptegoApp::HostListening { ref listener } => {
                match listener.accept() {
                    Ok((stream, _addr)) => {
                        *self = CryptegoApp::Connected { stream };
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        // TODO: do not unwrap
                        let addr = listener.local_addr().unwrap();
                        egui::CentralPanel::default().show(ctx, |ui| {
                            ui.heading(format!("Listening on {}...", addr));
                            if ui.button("Back").clicked() {
                                *self = CryptegoApp::Host {};
                            }
                        });
                    }
                    Err(e) => panic!("io error: {e}"),
                };
            }
            CryptegoApp::Join { addr } => {
                let response = egui::CentralPanel::default().show(ctx, |ui| {
                    // TODO: do not unwrap
                    ui.heading("Joining!");
                    ui.text_edit_singleline(addr);
                    if ui.button("Join").clicked() {
                        let stream = std::net::TcpStream::connect(&*addr).unwrap();
                        return Some(CryptegoApp::Connected { stream });
                    }
                    if ui.button("Back").clicked() {
                        return Some(CryptegoApp::Initial);
                    }

                    None
                });

                if let Some(state) = response.inner {
                    *self = state;
                }
            }
            CryptegoApp::Connected { stream } => {
                egui::CentralPanel::default().show(ctx, |ui| {
                    // TODO: do not unwrap
                    ui.heading("Connected!");
                    ui.label(stream.peer_addr().unwrap().to_string());

                    if ui.button("Quit").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            }
            CryptegoApp::Play { .. } => todo!(),
        }
    }
}

fn connect_to_host(
    addr: String,
) -> Result<transport::CborTcpTransport, transport::ConnectionError> {
    let stream = std::net::TcpStream::connect(&addr)?;
    println!("Connected to {addr}");
    Ok(transport::CborTcpTransport::new(stream)?)
}

fn host() -> Result<transport::CborTcpTransport, transport::ConnectionError> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    println!("Listening on {}", listener.local_addr()?);
    let (stream, addr) = listener.accept()?;
    println!("Connected to {addr}");
    Ok(transport::CborTcpTransport::new(stream)?)
}

#[rustfmt::skip]
pub const DEFAULT_PIECE_SETUP: [Rank; 40] = [
    Scout,      Miner,    Bomb,     Scout,      Miner,   Bomb,       Flag,  Bomb,       Miner,   Miner,
    Sergeant,   Bomb,     Sergeant, Major,      Colonel, Lieutenant, Bomb,  Lieutenant, Captain, Sergeant,
    Lieutenant, Sergeant, Bomb,     Spy,        General, Scout,      Major, Major,      Colonel, Scout,
    Captain,    Scout,    Scout,    Lieutenant, Scout,   Captain,    Miner, Marshall,   Scout,   Captain,
];

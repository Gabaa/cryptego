use std::{
    sync::mpsc::{channel, Receiver, RecvTimeoutError, SendError, Sender},
    time::Duration,
};

use cryptego_core::transport::Transport;
use serde::{de::DeserializeOwned, Serialize};

pub struct LocalProtocolConnection {
    name: String,

    tx: Sender<Vec<u8>>,
    rx: Receiver<Vec<u8>>,
}

impl LocalProtocolConnection {
    pub fn new_pair() -> (Self, Self) {
        let (tx1, rx1) = channel::<Vec<u8>>();
        let (tx2, rx2) = channel::<Vec<u8>>();

        (
            LocalProtocolConnection {
                name: String::from("Player 1"),
                tx: tx1,
                rx: rx2,
            },
            LocalProtocolConnection {
                name: String::from("Player 2"),
                tx: tx2,
                rx: rx1,
            },
        )
    }
}

const RECV_TIMEOUT: Duration = Duration::from_millis(3000);

impl Transport for LocalProtocolConnection {
    type Error = LocalProtocolConnectionError;

    fn recv<T: DeserializeOwned>(&mut self) -> Result<T, Self::Error> {
        eprintln!("{} receiving message", self.name);
        let bytes = self.rx.recv_timeout(RECV_TIMEOUT)?;
        let val = ciborium::from_reader(bytes.as_slice())?;
        Ok(val)
    }

    fn send<T: Serialize>(&mut self, message: &T) -> Result<(), Self::Error> {
        eprintln!("{} sending message", self.name);
        let mut buffer = Vec::new();
        ciborium::into_writer(message, &mut buffer)?;
        self.tx.send(buffer)?;
        Ok(())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum LocalProtocolConnectionError {
    #[error("recv timeout: {0}")]
    RecvTimeout(#[from] RecvTimeoutError),
    #[error("deserialize failed: {0}")]
    DeserializeFailed(#[from] ciborium::de::Error<std::io::Error>),
    #[error("serialize failed: {0}")]
    SerializeFailed(#[from] ciborium::ser::Error<std::io::Error>),
    #[error("send failed: {0}")]
    SendFailed(#[from] SendError<Vec<u8>>),
}

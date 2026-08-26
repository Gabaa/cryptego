use std::time::Duration;

use async_trait::async_trait;
use cryptego_core::{
    commit::CommitmentScheme,
    transport::{Message, Transport, TransportCloseError, TransportRecvError, TransportSendError},
};
use tokio::{
    sync::mpsc::{Receiver, Sender, channel},
    time::timeout,
};

#[derive(Debug)]
pub struct LocalProtocolConnection {
    name: String,

    tx: Sender<Vec<u8>>,
    rx: Receiver<Vec<u8>>,
}

impl LocalProtocolConnection {
    pub fn new_pair() -> (Self, Self) {
        let (tx1, rx1) = channel::<Vec<u8>>(5);
        let (tx2, rx2) = channel::<Vec<u8>>(5);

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

#[async_trait]
impl<CS: CommitmentScheme> Transport<CS> for LocalProtocolConnection {
    async fn recv(&mut self) -> Result<Message<CS>, TransportRecvError> {
        eprintln!("{} waiting for message", self.name);

        let bytes = match timeout(RECV_TIMEOUT, self.rx.recv()).await {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return Err(TransportRecvError::PeerDisconnected),
            Err(err) => return Err(TransportRecvError::ReceiveFailed(Box::new(err))),
        };

        let val = ciborium::from_reader(bytes.as_slice())
            .map_err(|e| TransportRecvError::DeserializeFailed(Box::new(e)))?;

        eprintln!("{} receiving message: {:?}", self.name, val);

        Ok(val)
    }

    async fn send(&mut self, message: Message<CS>) -> Result<(), TransportSendError> {
        eprintln!("{} sending message: {:?}", self.name, message);

        let mut buffer = Vec::new();

        ciborium::into_writer(&message, &mut buffer)
            .map_err(|err| TransportSendError::SerializeFailed(Box::new(err)))?;

        self.tx
            .send(buffer)
            .await
            .map_err(|err| TransportSendError::FailedToSend(Box::new(err)))?;

        Ok(())
    }

    async fn close(&mut self) -> Result<(), TransportCloseError> {
        Ok(())
    }

    fn peer_addr(&self) -> String {
        "hello!".to_owned()
    }
}

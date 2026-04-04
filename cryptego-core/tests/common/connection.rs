use std::{
    sync::{
        mpsc::{channel, Receiver, RecvTimeoutError, SendError, Sender},
        Arc,
    },
    time::Duration,
};

use cryptego_commit::CommitmentScheme;
use cryptego_core::transport::{Message, Transport, TransportRecvError, TransportSendError};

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

impl<CS: CommitmentScheme> Transport<CS> for LocalProtocolConnection {
    fn recv(&mut self) -> Result<Message<'_, CS>, TransportRecvError> {
        eprintln!("{} waiting for message", self.name);

        let bytes = self
            .rx
            .recv_timeout(RECV_TIMEOUT)
            .map_err(|_| TransportRecvError::NoMessage)?;

        let val = ciborium::from_reader(bytes.as_slice())
            .map_err(|e| TransportRecvError::DeserializeFailed(Arc::new(e)))?;

        eprintln!("{} receiving message: {:?}", self.name, val);

        Ok(val)
    }

    fn send(&mut self, message: Message<CS>) -> Result<(), TransportSendError> {
        eprintln!("{} sending message: {:?}", self.name, message);

        let mut buffer = Vec::new();

        ciborium::into_writer(&message, &mut buffer)
            .map_err(|err| TransportSendError::SerializeFailed(Box::new(err)))?;

        self.tx
            .send(buffer)
            .map_err(|err| TransportSendError::FailedToSend(Box::new(err)))?;

        Ok(())
    }
}

use async_trait::async_trait;
use cryptego_core::{
    commit::CommitmentScheme,
    transport::{Message, Transport, TransportRecvError, TransportSendError},
};

use tokio::sync::mpsc::{Receiver, Sender};

#[derive(Debug)]
pub struct ChannelTransport<CS: CommitmentScheme> {
    rx: Receiver<Message<CS>>,
    tx: Sender<Message<CS>>,
}

impl<CS: CommitmentScheme> ChannelTransport<CS> {
    pub fn new(rx: Receiver<Message<CS>>, tx: Sender<Message<CS>>) -> Self {
        ChannelTransport { rx, tx }
    }
}

#[async_trait]
impl<CS: CommitmentScheme> Transport<CS> for ChannelTransport<CS> {
    async fn recv(&mut self) -> Result<Message<CS>, TransportRecvError> {
        self.rx
            .recv()
            .await
            .ok_or(TransportRecvError::PeerDisconnected)
    }

    async fn send(&mut self, message: Message<CS>) -> Result<(), TransportSendError> {
        self.tx
            .send(message)
            .await
            .map_err(|err| TransportSendError::FailedToSend(Box::new(err)))
    }
}

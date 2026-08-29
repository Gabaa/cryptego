use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::{commit::CommitmentScheme, model::Position, protocol::poscv::VerifierChoice};

#[async_trait]
pub trait TransportListener<CS: CommitmentScheme>: Sized {
    type Output: Transport<CS>;
    type TransportListenerConfig;

    async fn listen(cfg: Self::TransportListenerConfig) -> Result<Self, TransportConnectError>;
    async fn accept(self) -> Result<Self::Output, TransportConnectError>;

    fn listen_addr(&self) -> String;
}

#[async_trait]
pub trait TransportConnector<CS: CommitmentScheme>: Sized {
    type Output: Transport<CS>;

    async fn connect(self) -> Result<Self::Output, TransportConnectError>;
}

#[async_trait]
pub trait Transport<CS: CommitmentScheme> {
    /// Receive a message.
    async fn recv(&mut self) -> Result<Message<CS>, TransportRecvError>;

    /// Send a message.
    async fn send(&mut self, message: Message<CS>) -> Result<(), TransportSendError>;

    /// Close the transport. After this method has been called, no messages can be sent or received.
    async fn close(&mut self) -> Result<(), TransportCloseError>;

    /// A string representation of the peer's address.
    fn peer_addr(&self) -> String;
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Message<CS: CommitmentScheme> {
    PublicParameters(CS::PublicParameters),
    Move(Position, Position),
    Opening(CS::Value, CS::Randomness),
    Openings(Vec<CS::Value>, Vec<CS::Randomness>),
    Commitments(Vec<CS::Commitment>),
    Randomness(Vec<CS::Randomness>),
    VerifierChoice(VerifierChoice),
    Permutation(Vec<usize>),
    Concede,
}

#[derive(Debug, thiserror::Error)]
pub enum TransportConnectError {
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
    #[error("Failed to bind.")]
    Bind(#[source] Box<dyn std::error::Error + Sync + Send>),
    #[error("Failed to connect.")]
    Connect(#[source] Box<dyn std::error::Error + Sync + Send>),
}

#[derive(Debug, thiserror::Error)]
pub enum TransportRecvError {
    #[error("io error: {0}")]
    IoError(#[from] std::io::Error),
    #[error("receive failed: {0}")]
    ReceiveFailed(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("deserialization error: {0}")]
    DeserializeFailed(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("Peer disconnected.")]
    PeerDisconnected,
}

#[derive(Debug, thiserror::Error)]
pub enum TransportSendError {
    #[error("serialization error: {0}")]
    SerializeFailed(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("failed to send: {0}")]
    FailedToSend(#[source] Box<dyn std::error::Error + Send + Sync>),
}

#[derive(Debug, thiserror::Error)]
pub enum TransportCloseError {
    #[error("Failed to close transport: {0}")]
    CloseFailed(#[source] Box<dyn std::error::Error + Send + Sync>),
}

use std::marker::PhantomData;

use async_trait::async_trait;
use cryptego_commit::CommitmentScheme;
use cryptego_core::transport::{Message, Transport, TransportRecvError, TransportSendError};
use futures::SinkExt;
use tokio::net::{
    TcpStream,
    tcp::{OwnedReadHalf, OwnedWriteHalf},
};
use tokio_stream::StreamExt;
use tokio_util::{
    bytes::{Buf, BufMut, Bytes},
    codec::{FramedRead, FramedWrite, LengthDelimitedCodec},
};
use tracing::error;

/// Maximum bytes read per message.
pub const MAX_READ_LENGTH: u64 = 8192;

#[derive(Debug)]
pub struct TcpTransport<CS: CommitmentScheme> {
    reader: FramedRead<OwnedReadHalf, LengthDelimitedCodec>,
    writer: FramedWrite<OwnedWriteHalf, LengthDelimitedCodec>,
    phantom: PhantomData<CS>,
}

impl<CS: CommitmentScheme> TcpTransport<CS> {
    pub fn new(stream: TcpStream) -> Result<Self, std::io::Error> {
        stream.set_nodelay(true)?;

        let (reader, writer) = stream.into_split();
        let reader = LengthDelimitedCodec::builder().new_read(reader);
        let writer = LengthDelimitedCodec::builder().new_write(writer);

        Ok(TcpTransport {
            reader,
            writer,
            phantom: PhantomData,
        })
    }
}

#[async_trait]
impl<CS: CommitmentScheme> Transport<CS> for TcpTransport<CS> {
    async fn recv(&mut self) -> Result<Message<CS>, TransportRecvError> {
        match self.reader.next().await {
            Some(Ok(bytes)) => {
                let message = ciborium::from_reader(bytes.reader());
                message.map_err(|err| TransportRecvError::DeserializeFailed(Box::new(err)))
            }
            Some(Err(err)) => {
                todo!("err: {err}");
            }
            None => Err(TransportRecvError::PeerDisconnected),
        }
    }

    async fn send(&mut self, message: Message<CS>) -> Result<(), TransportSendError> {
        let mut bytes = Vec::new();
        ciborium::into_writer(&message, (&mut bytes).writer()).map_err(|err| {
            error!("Failed ({err}) to serialize message: {message:?}");
            TransportSendError::SerializeFailed(Box::new(err))
        })?;

        self.writer
            .send(Bytes::from(bytes))
            .await
            .map_err(|err| TransportSendError::FailedToSend(Box::new(err)))
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConnectionError {
    #[error("io error")]
    IoError(#[from] std::io::Error),
    #[error("deserialize cbor failed")]
    CborDeserialize(#[from] ciborium::de::Error<std::io::Error>),
    #[error("serialize cbor failed")]
    CborSerialize(#[from] ciborium::ser::Error<std::io::Error>),
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::net::{TcpListener, TcpStream};

    use anyhow::Result;
    #[test]
    fn ciborium_on_tcp_stream() -> Result<()> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;

        let handle = std::thread::spawn(move || {
            let mut stream = TcpStream::connect(addr)?;

            let obj1 = "hello";
            let obj2 = 123;
            let obj3 = b"what up";

            ciborium::into_writer(&obj1, &stream)?;
            ciborium::into_writer(&obj2, &stream)?;
            ciborium::into_writer(&obj3, &stream)?;
            stream.flush()?;

            Ok::<(), anyhow::Error>(())
        });

        let (stream, _addr) = listener.accept()?;

        let obj1: String = ciborium::from_reader(&stream)?;
        let obj2: i32 = ciborium::from_reader(&stream)?;
        let obj3: Vec<u8> = ciborium::from_reader(&stream)?;

        assert_eq!(obj1, "hello");
        assert_eq!(obj2, 123);
        assert_eq!(obj3, b"what up");

        handle.join().unwrap()?;

        Ok(())
    }
}

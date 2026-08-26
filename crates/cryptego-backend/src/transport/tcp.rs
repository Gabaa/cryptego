use std::{
    marker::PhantomData,
    net::{SocketAddr, ToSocketAddrs},
};

use async_trait::async_trait;
use cryptego_core::{
    commit::CommitmentScheme,
    transport::{
        Message, Transport, TransportCloseError, TransportConnectError, TransportConnector,
        TransportListener, TransportRecvError, TransportSendError,
    },
};
use futures::SinkExt;
use tokio::net::{
    TcpListener, TcpStream,
    tcp::{OwnedReadHalf, OwnedWriteHalf},
};
use tokio_stream::StreamExt;
use tokio_util::{
    bytes::{Buf, BufMut, Bytes},
    codec::{FramedRead, FramedWrite, LengthDelimitedCodec},
};
use tracing::error;

#[derive(Debug)]
pub struct TcpTransportListener<CS: CommitmentScheme> {
    listener: TcpListener,
    phantom: PhantomData<CS>,
}

#[async_trait]
impl<CS: CommitmentScheme> TransportListener<CS> for TcpTransportListener<CS> {
    type Output = TcpTransport<CS>;
    type TransportListenerConfig = &'static str;

    async fn listen(socket_addr: &'static str) -> Result<Self, TransportConnectError> {
        let listener = TcpListener::bind(socket_addr).await?;
        Ok(TcpTransportListener {
            listener,
            phantom: PhantomData,
        })
    }

    async fn accept(self) -> Result<Self::Output, TransportConnectError> {
        match self.listener.accept().await {
            Ok((stream, remote_addr)) => Ok(TcpTransport::new(stream, remote_addr)?),
            Err(err) => todo!("Error while accepting connection: {err}"),
        }
    }

    fn listen_addr(&self) -> String {
        self.listener
            .local_addr()
            .expect("should not fail to get local address")
            .to_string()
    }
}

#[derive(Debug)]
pub struct TcpTransportConnector<CS: CommitmentScheme> {
    remote_addr: SocketAddr,
    phantom: PhantomData<CS>,
}

impl<CS: CommitmentScheme> TcpTransportConnector<CS> {
    pub fn new(remote_addrs: impl ToSocketAddrs) -> TcpTransportConnector<CS> {
        if let Some(remote_addr) = remote_addrs.to_socket_addrs().unwrap().next() {
            return TcpTransportConnector {
                remote_addr,
                phantom: PhantomData,
            };
        }

        todo!("no socket addresses")
    }
}

#[async_trait]
impl<CS: CommitmentScheme> TransportConnector<CS> for TcpTransportConnector<CS> {
    type Output = TcpTransport<CS>;

    async fn connect(self) -> Result<Self::Output, TransportConnectError> {
        let stream = TcpStream::connect(&self.remote_addr).await?;
        Ok(TcpTransport::new(stream, self.remote_addr)?)
    }
}

#[derive(Debug)]
pub struct TcpTransport<CS: CommitmentScheme> {
    reader: FramedRead<OwnedReadHalf, LengthDelimitedCodec>,
    writer: FramedWrite<OwnedWriteHalf, LengthDelimitedCodec>,
    remote_addr: SocketAddr,
    phantom: PhantomData<CS>,
}

impl<CS: CommitmentScheme> TcpTransport<CS> {
    pub fn new(stream: TcpStream, remote_addr: SocketAddr) -> Result<Self, std::io::Error> {
        stream.set_nodelay(true)?;

        let (reader, writer) = stream.into_split();
        let reader = LengthDelimitedCodec::builder().new_read(reader);
        let writer = LengthDelimitedCodec::builder().new_write(writer);

        Ok(TcpTransport {
            reader,
            writer,
            remote_addr,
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

    async fn close(&mut self) -> Result<(), TransportCloseError> {
        self.writer
            .close()
            .await
            .map_err(|err| TransportCloseError::CloseFailed(Box::new(err)))?;
        Ok(())
    }

    fn peer_addr(&self) -> String {
        self.remote_addr.to_string()
    }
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

use std::{io::Read, net::TcpStream, sync::Arc, time::Duration};

use cryptego_commit::CommitmentScheme;
use cryptego_core::transport::{Message, Transport, TransportRecvError, TransportSendError};

/// Maximum bytes read per message.
pub const MAX_READ_LENGTH: u64 = 8192;

#[derive(Debug)]
pub struct TcpTransport {
    stream: TcpStream,
}

impl TcpTransport {
    pub fn new(stream: TcpStream) -> Result<Self, std::io::Error> {
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        Ok(TcpTransport { stream })
    }
}

impl<CS: CommitmentScheme> Transport<CS> for TcpTransport {
    fn recv(&mut self) -> Result<Message<'_, CS>, TransportRecvError> {
        let bounded_stream = self.stream.try_clone()?.take(MAX_READ_LENGTH);
        let message = ciborium::from_reader(bounded_stream);

        if let Err(ciborium::de::Error::Io(err)) = &message
            && err.kind() == std::io::ErrorKind::WouldBlock
        {
            return Err(TransportRecvError::NoMessage);
        }

        message.map_err(|err| TransportRecvError::DeserializeFailed(Arc::new(err)))
    }

    fn send(&mut self, message: Message<CS>) -> Result<(), TransportSendError> {
        ciborium::into_writer(&message, &mut self.stream)
            .map_err(|err| TransportSendError::SerializeFailed(Box::new(err)))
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

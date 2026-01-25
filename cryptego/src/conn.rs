use std::{io::Read, net::TcpStream, time::Duration, vec::Vec};

use cryptego_core::{
    commitment::pedersen::{Commitment, ParameterSet, PedersenCommitment, Randomness, Value},
    conn::ProtocolConnection,
    protocol::poscv::VerifierChoice,
};
use serde::{de::DeserializeOwned, Serialize};

/// Maximum bytes read per message.
pub const MAX_READ_LENGTH: u64 = 8192;

#[derive(Debug)]
pub struct ProtocolConnectionImpl {
    stream: TcpStream,
}

impl ProtocolConnectionImpl {
    pub fn new(stream: TcpStream) -> Result<Self, std::io::Error> {
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        Ok(ProtocolConnectionImpl { stream })
    }

    fn read_object<T: DeserializeOwned>(
        &mut self,
    ) -> Result<T, ciborium::de::Error<std::io::Error>> {
        let bounded_stream = self.stream.try_clone()?.take(MAX_READ_LENGTH);
        ciborium::from_reader(bounded_stream)
    }

    fn write_object<T: Serialize>(
        &mut self,
        value: T,
    ) -> Result<(), ciborium::ser::Error<std::io::Error>> {
        ciborium::into_writer(&value, &mut self.stream)
    }
}

impl ProtocolConnection<PedersenCommitment> for ProtocolConnectionImpl {
    type Error = ConnectionError;

    fn recv_public_parameters(&mut self) -> Result<ParameterSet, ConnectionError> {
        Ok(self.read_object()?)
    }

    fn recv_commitments(&mut self) -> Result<Vec<Commitment>, ConnectionError> {
        Ok(self.read_object()?)
    }

    fn recv_choice(&mut self) -> Result<VerifierChoice, ConnectionError> {
        Ok(self.read_object()?)
    }

    fn recv_openings(&mut self) -> Result<(Vec<Value>, Vec<Randomness>), ConnectionError> {
        Ok(self.read_object()?)
    }

    fn recv_permutation(&mut self) -> Result<Vec<usize>, ConnectionError> {
        Ok(self.read_object()?)
    }

    fn recv_randomness(&mut self) -> Result<Vec<Randomness>, ConnectionError> {
        Ok(self.read_object()?)
    }

    fn send_public_parameters(&mut self, parameters: &ParameterSet) -> Result<(), ConnectionError> {
        Ok(self.write_object(parameters)?)
    }

    fn send_commitments(&mut self, commitments: &[Commitment]) -> Result<(), ConnectionError> {
        Ok(self.write_object(commitments)?)
    }

    fn send_choice(&mut self, choice: VerifierChoice) -> Result<(), ConnectionError> {
        Ok(self.write_object(choice)?)
    }

    fn send_openings(
        &mut self,
        values: &[Value],
        randomness: &[Randomness],
    ) -> Result<(), ConnectionError> {
        Ok(self.write_object((values, randomness))?)
    }

    fn send_permutation(&mut self, permutation: &[usize]) -> Result<(), ConnectionError> {
        Ok(self.write_object(permutation)?)
    }

    fn send_randomness(&mut self, randomness: &[Randomness]) -> Result<(), ConnectionError> {
        Ok(self.write_object(randomness)?)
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

    use anyhow::{Context, Result};

    #[test]
    fn ciborium_on_tcp_stream() -> Result<()> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;

        let handle = std::thread::spawn(move || {
            let mut stream = TcpStream::connect(addr)?;

            let obj1 = "hello";
            let obj2 = 123;
            let obj3 = b"what up";

            ciborium::into_writer(&obj1, &stream).context("")?;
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

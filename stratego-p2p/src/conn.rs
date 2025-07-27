use std::{
    io::{BufRead, Read, Write},
    net::TcpStream,
    time::Duration,
};

use anyhow::{Context, Result};
use serde::{de::DeserializeOwned, Serialize};
use stratego_p2p_core::{
    commitment::pedersen::{Commitment, ParameterSet, PedersenCommitment, Randomness, Value},
    conn::ProtocolConnection,
    protocol::poscv::VerifierChoice,
};

/// Maximum bytes read per message.
pub const MAX_READ_LENGTH: u64 = 8192;

#[derive(Debug)]
pub struct ProtocolConnectionImpl {
    stream: TcpStream,
}

impl ProtocolConnectionImpl {
    pub fn new(stream: TcpStream) -> Result<Self> {
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        Ok(ProtocolConnectionImpl { stream })
    }

    fn read_object<T: DeserializeOwned>(&mut self) -> Result<T> {
        let bounded_stream = self.stream.try_clone()?.take(MAX_READ_LENGTH);
        ciborium::from_reader(bounded_stream).context("failed to read value from stream")
    }

    fn write_object<T: Serialize>(&mut self, value: T) -> Result<()> {
        ciborium::into_writer(&value, &mut self.stream).context("failed to write value to stream")
    }
}

impl ProtocolConnection<PedersenCommitment> for ProtocolConnectionImpl {
    fn recv_public_parameters(&mut self) -> ParameterSet {
        self.read_object()
            .expect("failed to read public parameters")
    }

    fn recv_commitments(&mut self) -> Vec<Commitment> {
        self.read_object().expect("failed to read commitments")
    }

    fn recv_choice(&mut self) -> VerifierChoice {
        self.read_object().expect("failed to read choice")
    }

    fn recv_openings(&mut self) -> (Vec<Value>, Vec<Randomness>) {
        self.read_object().expect("failed to read openings")
    }

    fn recv_permutation(&mut self) -> Vec<usize> {
        self.read_object().expect("failed to read permutations")
    }

    fn recv_randomness(&mut self) -> Vec<Randomness> {
        self.read_object().expect("failed to read randomness")
    }

    fn send_public_parameters(&mut self, parameters: &ParameterSet) {
        self.write_object(parameters)
            .expect("failed to send public parameters");
    }

    fn send_commitments(&mut self, commitments: &[Commitment]) {
        self.write_object(commitments)
            .expect("failed to send commitments");
    }

    fn send_choice(&mut self, choice: VerifierChoice) {
        self.write_object(choice).expect("failed to send choice");
    }

    fn send_openings(&mut self, values: &[Value], randomness: &[Randomness]) {
        self.write_object((values, randomness))
            .expect("failed to send openings");
    }

    fn send_permutation(&mut self, permutation: &[usize]) {
        self.write_object(permutation)
            .expect("failed to send permutation");
    }

    fn send_randomness(&mut self, randomness: &[Randomness]) {
        self.write_object(randomness)
            .expect("failed to send randomness");
    }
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

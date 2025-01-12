use std::{
    io::{BufRead, BufReader, BufWriter, Read, Write},
    net::TcpStream,
};

use anyhow::Result;
use serde::{Deserialize, Serialize};
use stratego_p2p_core::{
    commitment::pedersen::{Commitment, ParameterSet, PedersenCommitment, Randomness, Value},
    conn::ProtocolConnection,
    protocol::poscv::VerifierChoice,
};

/// Maximum read per
pub const MAX_READ_LENGTH: u64 = 8192;

#[derive(Debug)]
pub struct ProtocolConnectionImpl {
    stream: TcpStream,
}

impl ProtocolConnectionImpl {
    pub fn new(stream: TcpStream) -> Result<Self> {
        Ok(ProtocolConnectionImpl { stream })
    }

    fn reader(&self) -> Result<impl BufRead> {
        Ok(BufReader::new(self.stream.try_clone()?).take(MAX_READ_LENGTH))
    }

    fn writer(&self) -> Result<impl Write> {
        Ok(BufWriter::new(self.stream.try_clone()?))
    }

    fn read_object<'a, T>(&mut self, buf: &'a mut String) -> T
    where
        T: Deserialize<'a>,
    {
        self.reader()
            .unwrap()
            .read_line(buf)
            .expect("should receive line feed");
        serde_json::from_str(buf).unwrap()
    }

    fn write_object<T: Serialize>(&mut self, value: T) {
        let bytes = serde_json::to_vec(&value).unwrap();
        let mut writer = self.writer().unwrap();
        writer.write_all(&bytes).unwrap();
        writer.write_all(&[b'\n']).unwrap();
    }
}

impl ProtocolConnection<PedersenCommitment> for ProtocolConnectionImpl {
    fn recv_public_parameters(&mut self) -> ParameterSet {
        self.read_object(&mut String::new())
    }

    fn recv_commitments(&mut self) -> Vec<Commitment> {
        self.read_object(&mut String::new())
    }

    fn recv_choice(&mut self) -> VerifierChoice {
        self.read_object(&mut String::new())
    }

    fn recv_openings(&mut self) -> (Vec<Value>, Vec<Randomness>) {
        self.read_object(&mut String::new())
    }

    fn recv_permutation(&mut self) -> Vec<usize> {
        self.read_object(&mut String::new())
    }

    fn recv_randomness(&mut self) -> Vec<Randomness> {
        self.read_object(&mut String::new())
    }

    fn send_public_parameters(&mut self, parameters: &ParameterSet) {
        self.write_object(parameters)
    }

    fn send_commitments(&mut self, commitments: &[Commitment]) {
        self.write_object(commitments)
    }

    fn send_choice(&mut self, choice: VerifierChoice) {
        self.write_object(choice)
    }

    fn send_openings(&mut self, values: &[Value], randomness: &[Randomness]) {
        self.write_object((values, randomness))
    }

    fn send_permutation(&mut self, permutation: &[usize]) {
        self.write_object(permutation)
    }

    fn send_randomness(&mut self, randomness: &[Randomness]) {
        self.write_object(randomness)
    }
}

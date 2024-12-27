use std::{
    io::{BufReader, BufWriter, Read, Write},
    net::TcpStream,
};

use anyhow::Result;
use stratego_p2p_core::{
    commitment::pedersen::{Commitment, ParameterSet, PedersenCommitment, Randomness, Value},
    conn::ProtocolConnection,
    protocol::poscv::VerifierChoice,
};

pub struct ProtocolConnectionImpl {
    reader: BufReader<TcpStream>,
    writer: BufWriter<TcpStream>,
}

impl ProtocolConnectionImpl {
    pub fn new(stream: TcpStream) -> Result<Self> {
        Ok(ProtocolConnectionImpl {
            reader: BufReader::new(stream.try_clone()?),
            writer: BufWriter::new(stream),
        })
    }
}

impl ProtocolConnection<PedersenCommitment> for ProtocolConnectionImpl {
    fn recv_public_parameters(&mut self) -> ParameterSet {
        todo!()
    }

    fn recv_commitments(&mut self) -> Vec<Commitment> {
        todo!()
    }

    fn recv_choice(&mut self) -> VerifierChoice {
        todo!()
    }

    fn recv_openings(&mut self) -> (Vec<Value>, Vec<Randomness>) {
        todo!()
    }

    fn recv_permutation(&mut self) -> Vec<usize> {
        todo!()
    }

    fn recv_randomness(&mut self) -> Vec<Randomness> {
        todo!()
    }

    fn send_public_parameters(&mut self, parameters: &ParameterSet) {
        todo!()
    }

    fn send_commitments(&mut self, commitment: &[Commitment]) {
        todo!()
    }

    fn send_choice(&mut self, choice: VerifierChoice) {
        todo!()
    }

    fn send_openings(&mut self, values: &[Value], randomness: &[Randomness]) {
        todo!()
    }

    fn send_permutation(&mut self, permutation: &[usize]) {
        todo!()
    }

    fn send_randomness(&mut self, randomness: &[Randomness]) {
        todo!()
    }
}

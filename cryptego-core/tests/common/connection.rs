use cryptego_core::{
    commitment::{AdditiveCommitmentScheme, CommitmentScheme},
    conn::ProtocolConnection,
    protocol::poscv::VerifierChoice,
};
use std::{
    iter::zip,
    sync::mpsc::{channel, Receiver, RecvTimeoutError, SendError, Sender},
    time::Duration,
};

pub struct LocalProtocolConnection<CS: AdditiveCommitmentScheme> {
    name: String,

    tx_pp: Sender<CS::PublicParameters>,
    rx_pp: Receiver<CS::PublicParameters>,

    tx_cm: Sender<CS::Commitment>,
    rx_cm: Receiver<CS::Commitment>,

    tx_choice: Sender<VerifierChoice>,
    rx_choice: Receiver<VerifierChoice>,

    tx_perm: Sender<Vec<usize>>,
    rx_perm: Receiver<Vec<usize>>,

    tx_rand: Sender<CS::Randomness>,
    rx_rand: Receiver<CS::Randomness>,

    tx_val: Sender<CS::Value>,
    rx_val: Receiver<CS::Value>,
}

impl<CS: AdditiveCommitmentScheme> LocalProtocolConnection<CS> {
    pub fn new_pair() -> (Self, Self) {
        // Sending/receiving public parameters
        let (tx_pp1, rx_pp1) = channel::<CS::PublicParameters>();
        let (tx_pp2, rx_pp2) = channel::<CS::PublicParameters>();

        // Sending/receiving commitments
        let (tx_cm1, rx_cm1) = channel::<CS::Commitment>();
        let (tx_cm2, rx_cm2) = channel::<CS::Commitment>();

        // Sending/receiving choices
        let (tx_choice1, rx_choice1) = channel::<VerifierChoice>();
        let (tx_choice2, rx_choice2) = channel::<VerifierChoice>();

        // Sending/receiving permutations
        let (tx_perm1, rx_perm1) = channel::<Vec<usize>>();
        let (tx_perm2, rx_perm2) = channel::<Vec<usize>>();

        // Sending/receiving randomness
        let (tx_rand1, rx_rand1) = channel::<CS::Randomness>();
        let (tx_rand2, rx_rand2) = channel::<CS::Randomness>();

        // Sending/receiving values
        let (tx_val1, rx_val1) = channel::<CS::Value>();
        let (tx_val2, rx_val2) = channel::<CS::Value>();

        (
            LocalProtocolConnection {
                name: String::from("Player 1"),
                tx_pp: tx_pp1,
                rx_pp: rx_pp2,
                tx_cm: tx_cm1,
                rx_cm: rx_cm2,
                tx_choice: tx_choice1,
                rx_choice: rx_choice2,
                tx_perm: tx_perm1,
                rx_perm: rx_perm2,
                tx_rand: tx_rand1,
                rx_rand: rx_rand2,
                tx_val: tx_val1,
                rx_val: rx_val2,
            },
            LocalProtocolConnection {
                name: String::from("Player 2"),
                tx_pp: tx_pp2,
                rx_pp: rx_pp1,
                tx_cm: tx_cm2,
                rx_cm: rx_cm1,
                tx_choice: tx_choice2,
                rx_choice: rx_choice1,
                tx_perm: tx_perm2,
                rx_perm: rx_perm1,
                tx_rand: tx_rand2,
                rx_rand: rx_rand1,
                tx_val: tx_val2,
                rx_val: rx_val1,
            },
        )
    }
}

const RECV_TIMEOUT: Duration = Duration::from_millis(3000);

impl<CS: AdditiveCommitmentScheme> ProtocolConnection<CS> for LocalProtocolConnection<CS> {
    type Error = LocalProtocolConnectionError;

    fn recv_public_parameters(
        &mut self,
    ) -> Result<<CS as CommitmentScheme>::PublicParameters, LocalProtocolConnectionError> {
        eprintln!("{} receiving public parameters", self.name);
        Ok(self.rx_pp.recv_timeout(RECV_TIMEOUT)?)
    }

    fn recv_commitments(
        &mut self,
    ) -> Result<Vec<<CS as CommitmentScheme>::Commitment>, LocalProtocolConnectionError> {
        eprintln!("{} receiving commitments", self.name);
        let mut commitments = Vec::with_capacity(40);

        for _ in 0..40 {
            let commitment = self.rx_cm.recv_timeout(RECV_TIMEOUT)?;
            commitments.push(commitment);
        }

        Ok(commitments)
    }

    fn recv_choice(&mut self) -> Result<VerifierChoice, LocalProtocolConnectionError> {
        eprintln!("{} receiving choice", self.name);
        Ok(self.rx_choice.recv_timeout(RECV_TIMEOUT)?)
    }

    fn recv_openings(
        &mut self,
    ) -> Result<
        (
            Vec<<CS as CommitmentScheme>::Value>,
            Vec<<CS as CommitmentScheme>::Randomness>,
        ),
        LocalProtocolConnectionError,
    > {
        eprintln!("{} receiving openings", self.name);
        let mut values = Vec::with_capacity(40);
        let mut randomness = Vec::with_capacity(40);

        for _ in 0..40 {
            let val = self.rx_val.recv_timeout(RECV_TIMEOUT)?;
            values.push(val);
            let rand = self.rx_rand.recv_timeout(RECV_TIMEOUT)?;
            randomness.push(rand);
        }

        Ok((values, randomness))
    }

    fn recv_permutation(&mut self) -> Result<Vec<usize>, LocalProtocolConnectionError> {
        eprintln!("{} receiving permutation", self.name);
        Ok(self.rx_perm.recv_timeout(RECV_TIMEOUT)?)
    }

    fn recv_randomness(
        &mut self,
    ) -> Result<Vec<<CS as CommitmentScheme>::Randomness>, LocalProtocolConnectionError> {
        let mut randomness = Vec::with_capacity(40);

        for _ in 0..40 {
            let rand = self.rx_rand.recv_timeout(RECV_TIMEOUT)?;
            randomness.push(rand);
        }

        Ok(randomness)
    }

    fn send_public_parameters(
        &mut self,
        parameters: &CS::PublicParameters,
    ) -> Result<(), LocalProtocolConnectionError> {
        eprintln!("{} sending public parameters", self.name);
        self.tx_pp.send(parameters.clone())?;
        Ok(())
    }

    fn send_commitments(
        &mut self,
        commitments: &[CS::Commitment],
    ) -> Result<(), LocalProtocolConnectionError> {
        eprintln!("{} sending commitments", self.name);
        for cm in commitments {
            self.tx_cm.send(cm.clone())?;
        }
        Ok(())
    }

    fn send_choice(&mut self, choice: VerifierChoice) -> Result<(), LocalProtocolConnectionError> {
        eprintln!("{} sending choice", self.name);
        self.tx_choice.send(choice)?;
        Ok(())
    }

    fn send_openings(
        &mut self,
        values: &[CS::Value],
        randomness: &[CS::Randomness],
    ) -> Result<(), LocalProtocolConnectionError> {
        eprintln!("{} sending openings", self.name);
        for (value, randomness) in zip(values, randomness) {
            self.tx_val.send(value.clone())?;
            self.tx_rand.send(randomness.clone())?;
        }
        Ok(())
    }

    fn send_permutation(
        &mut self,
        permutation: &[usize],
    ) -> Result<(), LocalProtocolConnectionError> {
        eprintln!("{} sending permutation", self.name);
        self.tx_perm.send(permutation.to_vec())?;
        Ok(())
    }

    fn send_randomness(
        &mut self,
        randomness: &[CS::Randomness],
    ) -> Result<(), LocalProtocolConnectionError> {
        for rand in randomness {
            self.tx_rand.send(rand.clone())?;
        }

        Ok(())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum LocalProtocolConnectionError {
    #[error("recv timeout")]
    RecvTimeout(#[from] RecvTimeoutError),
    #[error("send failed")]
    SendFailed,
}

impl<T> From<SendError<T>> for LocalProtocolConnectionError {
    fn from(_value: SendError<T>) -> Self {
        LocalProtocolConnectionError::SendFailed
    }
}

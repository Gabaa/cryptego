use crypto_bigint::U512;
use rand::prelude::SliceRandom;
use rand::thread_rng;
use std::iter::repeat_with;
use std::sync::{Arc, Mutex};
use stratego_p2p::commitment::pedersen::{ParameterSet, PedersenCommitment};
use stratego_p2p::commitment::CommitmentScheme;
use stratego_p2p::model::Rank;
use stratego_p2p::model::Rank::{
    Bomb, Captain, Colonel, Flag, General, Lieutenant, Major, Marshall, Miner, Scout, Sergeant, Spy,
};
use stratego_p2p::protocol::{ProtocolConnection, VerifierChoice};
use stratego_p2p::state::game::GameState;
use stratego_p2p::state::setup::{SetupError, SetupState};

#[rustfmt::skip]
pub const DEFAULT_PIECE_SETUP: [Rank; 40] = [
    Scout,      Miner,    Bomb,     Scout,      Miner,   Bomb,       Flag,  Bomb,       Miner,   Miner,
    Sergeant,   Bomb,     Sergeant, Major,      Colonel, Lieutenant, Bomb,  Lieutenant, Captain, Sergeant,
    Lieutenant, Sergeant, Bomb,     Spy,        General, Scout,      Major, Major,      Colonel, Scout,
    Captain,    Scout,    Scout,    Lieutenant, Scout,   Captain,    Miner, Marshall,   Scout,   Captain,
];

pub struct MockProtocolConnection {
    inner_state: Arc<Mutex<InnerState>>,
}

impl MockProtocolConnection {
    pub fn new() -> MockProtocolConnection {
        MockProtocolConnection {
            inner_state: Arc::new(Mutex::new(InnerState::new())),
        }
    }
}

struct InnerState {
    remote_pp: Option<ParameterSet>,
    local_pp: Option<ParameterSet>,
}

impl InnerState {
    fn new() -> InnerState {
        InnerState {
            remote_pp: None,
            local_pp: None,
        }
    }
}

impl ProtocolConnection<PedersenCommitment> for MockProtocolConnection {
    fn recv_public_parameters(&self) -> ParameterSet {
        let pp = PedersenCommitment::generate_public_parameters(256);
        self.inner_state.lock().unwrap().remote_pp = Some(pp.clone());
        pp
    }

    fn recv_commitment(&self) -> U512 {
        todo!()
    }

    fn recv_commitments(&self) -> Vec<U512> {
        let guard = self.inner_state.lock().unwrap();
        let pp = guard.local_pp.as_ref().unwrap();

        repeat_with(|| PedersenCommitment::commit(pp, &U512::from_u8(1u8)).0)
            .take(40)
            .collect()
    }

    fn recv_choice(&self) -> VerifierChoice {
        [
            VerifierChoice::RevealPermutationAndBlinding,
            VerifierChoice::RevealInnerValues,
        ]
        .choose(&mut thread_rng())
        .unwrap()
        .to_owned()
    }

    fn recv_opening(&self) -> (U512, U512) {
        todo!()
    }

    fn recv_openings(&self) -> (Vec<U512>, Vec<U512>) {
        todo!()
    }

    fn recv_permutation(&self) -> Vec<usize> {
        todo!()
    }

    fn send_public_parameters(&self, parameters: &ParameterSet) {
        self.inner_state.lock().unwrap().local_pp = Some(parameters.clone());
    }

    fn send_commitment(&self, _commitment: &U512) {}

    fn send_commitments(&self, _commitment: &[U512]) {}

    fn send_choice(&self, choice: VerifierChoice) {}

    fn send_opening(&self, value: &U512, randomness: &U512) {}

    fn send_openings(&self, values: &[U512], randomness: &[U512]) {}

    fn send_permutation(&self, permutation: &[usize]) {}
}

pub fn default_setup_state() -> Result<SetupState<PedersenCommitment>, SetupError> {
    let mut state = SetupState::new(true);

    for x in 0..10 {
        for y in 0..4 {
            state.add_piece((x, y), DEFAULT_PIECE_SETUP[x + y * 10])?;
        }
    }

    Ok(state)
}

pub fn default_game_state() -> Result<GameState<PedersenCommitment>, SetupError> {
    let setup_state = default_setup_state()?;
    let conn = MockProtocolConnection::new();
    setup_state.setup(&conn)
}

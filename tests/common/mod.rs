use crypto_bigint::U512;
use rand::prelude::SliceRandom;
use rand::thread_rng;
use std::iter::zip;
use std::sync::{Arc, Mutex};
use stratego_p2p::commitment::pedersen::{ParameterSet, PedersenCommitment};
use stratego_p2p::commitment::CommitmentScheme;
use stratego_p2p::model::Rank;
use stratego_p2p::model::Rank::{
    Bomb, Captain, Colonel, Flag, General, Lieutenant, Major, Marshall, Miner, Scout, Sergeant, Spy,
};
use stratego_p2p::protocol::{ProtocolConnection, VerifierChoice};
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

    pub fn set_pp_fn(&self, pp_fn: Box<dyn Fn() -> ParameterSet>) {
        self.inner_state.lock().unwrap().pp_fn = Box::new(pp_fn);
    }
}

struct InnerState {
    // Values created by "remote" client
    remote_pp: Option<ParameterSet>,
    rank_commit_rand: Option<Vec<U512>>,

    // Values received from local client
    local_pp: Option<ParameterSet>,

    // Functions for what to receive and send
    pp_fn: Box<dyn Fn() -> ParameterSet>,
    rank_commit_fn: Box<dyn Fn(&ParameterSet) -> (Vec<U512>, Vec<U512>)>,
    rank_open_fn: Box<dyn Fn(&[U512]) -> (Vec<U512>, Vec<U512>)>,
}

impl InnerState {
    fn new() -> InnerState {
        InnerState {
            remote_pp: None,
            rank_commit_rand: None,
            local_pp: None,
            pp_fn: Box::new(|| PedersenCommitment::generate_public_parameters(256)),
            rank_commit_fn: Box::new(|pp| {
                DEFAULT_PIECE_SETUP
                    .iter()
                    .map(|r| PedersenCommitment::commit(pp, &U512::from_u8(*r as u8)))
                    .collect()
            }),
            rank_open_fn: Box::new(|rand| {
                zip(DEFAULT_PIECE_SETUP, rand)
                    .map(|(rank, r)| (U512::from_u8(rank as u8), r))
                    .collect()
            }),
        }
    }
}

impl ProtocolConnection<PedersenCommitment> for MockProtocolConnection {
    fn recv_public_parameters(&self) -> ParameterSet {
        let mut guard = self.inner_state.lock().unwrap();
        let pp = (*guard.pp_fn)();
        guard.remote_pp = Some(pp.clone());
        pp
    }

    fn recv_commitments(&self) -> Vec<U512> {
        let mut guard = self.inner_state.lock().unwrap();
        let pp = guard.local_pp.as_ref().unwrap();

        let (rank_commit_comm, rank_commit_rand) = (*guard.rank_commit_fn)(pp);

        guard.rank_commit_rand = Some(rank_commit_rand);
        rank_commit_comm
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

    fn recv_openings(&self) -> (Vec<U512>, Vec<U512>) {
        let guard = self.inner_state.lock().unwrap();
        let r = guard.rank_commit_rand.as_ref().unwrap();

        (*guard.rank_open_fn)(r)
    }

    fn recv_permutation(&self) -> Vec<usize> {
        (0..40).collect()
    }

    fn send_public_parameters(&self, parameters: &ParameterSet) {
        self.inner_state.lock().unwrap().local_pp = Some(parameters.clone());
    }

    fn send_commitments(&self, _commitment: &[U512]) {}

    fn send_choice(&self, _choice: VerifierChoice) {}

    fn send_openings(&self, _values: &[U512], _randomness: &[U512]) {}

    fn send_permutation(&self, _permutation: &[usize]) {}
}

pub fn default_setup_state(
    starting_player: bool,
) -> Result<SetupState<PedersenCommitment>, SetupError> {
    let mut state = SetupState::new(starting_player);

    for x in 0..10 {
        for y in 0..4 {
            let position = if starting_player {
                (x, y)
            } else {
                (9 - x, 9 - y)
            };
            state.add_piece(position, DEFAULT_PIECE_SETUP[x + y * 10])?;
        }
    }

    Ok(state)
}

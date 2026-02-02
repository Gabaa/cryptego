use std::marker::PhantomData;

use cryptego_commit::CommitmentScheme;

use crate::transport::Transport;

pub mod play;
pub mod poscv;
pub mod setup;

#[derive(Debug)]
pub struct Protocol<CS: CommitmentScheme, T: Transport> {
    transport: T,
    phantom: PhantomData<CS>,
}

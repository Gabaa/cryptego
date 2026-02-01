use std::marker::PhantomData;

use cryptego_commit::CommitmentScheme;

use crate::conn::ProtocolConnection;

pub mod play;
pub mod poscv;
pub mod setup;

#[derive(Debug)]
pub struct Protocol<CS: CommitmentScheme, C: ProtocolConnection<CS>> {
    connection: C,
    phantom: PhantomData<CS>,
}

use std::marker::PhantomData;

use cryptego_commit::CommitmentScheme;

use crate::transport::Transport;

pub mod play;
pub mod poscv;
pub mod setup;

/// Protocol for communicating during a game.
///
/// - Coordinates incoming and outgoing network communication.
/// - Validates commitments and proofs.
#[derive(Debug)]
pub struct Protocol<CS: CommitmentScheme, T: Transport<CS>> {
    // TODO: move this to its own thread and communicate with channels. where should the thread
    //  handle be?
    transport: T,
    phantom: PhantomData<CS>,
}

impl<CS: CommitmentScheme, T: Transport<CS>> Protocol<CS, T> {
    pub fn new(transport: T) -> Self {
        Protocol {
            transport,
            phantom: PhantomData,
        }
    }
}

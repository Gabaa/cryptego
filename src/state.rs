use crate::commitment::CommitmentScheme;
use crate::model::Rank;

pub mod game;
pub mod setup;

pub type Position = (usize, usize);

#[derive(Debug)]
pub struct KnownCommitment<CS: CommitmentScheme> {
    value: CS::Value,
    randomness: CS::Randomness,
    commitment: CS::Commitment,
}

#[derive(Debug)]
pub enum Commitment<CS: CommitmentScheme> {
    Closed(CS::Commitment),
    Opened(KnownCommitment<CS>),
}

#[derive(Debug)]
pub enum Piece<CS: CommitmentScheme> {
    Friendly {
        rank: Rank,
        move_com: KnownCommitment<CS>,
        rank_com: KnownCommitment<CS>,
    },
    Enemy {
        move_com: Commitment<CS>,
        rank_com: Commitment<CS>,
    },
}

#[cfg(test)]
pub mod test_tools {
    use crate::commitment::pedersen::PedersenCommitment;
    use crate::commitment::CommitmentScheme;
    use crate::model::Rank;
    use crate::model::Rank::{
        Bomb, Captain, Colonel, Flag, General, Lieutenant, Major, Marshall, Miner, Scout, Sergeant,
        Spy,
    };
    use crate::protocol::MockProtocolConnection;
    use crate::state::game::GameState;
    use crate::state::setup::{SetupError, SetupState};
    use crypto_bigint::Uint;

    #[rustfmt::skip]
    pub const DEFAULT_PIECE_SETUP: [Rank; 40] = [
        Scout,      Miner,    Bomb,     Scout,      Miner,   Bomb,       Flag,  Bomb,       Miner,   Miner,
        Sergeant,   Bomb,     Sergeant, Major,      Colonel, Lieutenant, Bomb,  Lieutenant, Captain, Sergeant,
        Lieutenant, Sergeant, Bomb,     Spy,        General, Scout,      Major, Major,      Colonel, Scout,
        Captain,    Scout,    Scout,    Lieutenant, Scout,   Captain,    Miner, Marshall,   Scout,   Captain,
    ];

    pub fn default_setup_state() -> Result<SetupState<PedersenCommitment>, SetupError> {
        let mut state = SetupState::new(true);

        for x in 0..10 {
            for y in 0..4 {
                state.add_piece((x, y), DEFAULT_PIECE_SETUP[x + y * 10])?;
            }
        }

        Ok(state)
    }

    pub fn default_game_state() -> Result<
        (
            GameState<PedersenCommitment>,
            MockProtocolConnection<PedersenCommitment>,
        ),
        SetupError,
    > {
        let state = default_setup_state()?;

        let mut conn = MockProtocolConnection::new();

        // As prover:
        conn.expect_recv_public_parameters()
            .return_const(PedersenCommitment::generate_public_parameters(256));
        conn.expect_send_commitments().times(2).return_const(());

        // As verifier:
        conn.expect_send_public_parameters().return_const(());
        conn.expect_recv_commitments()
            .times(2)
            .returning(|| vec![Uint::from(2u8); 40]);

        let res = state.setup(&conn);
        conn.checkpoint();
        res.map(|state| (state, conn))
    }
}

pub mod prover {
    use crate::commitment::CommitmentScheme;
    use crate::protocol::ProtocolConnection;

    pub fn receive_public_parameters<CS: CommitmentScheme>(
        receiver: &impl ProtocolConnection<CS>,
    ) -> CS::PublicParameters {
        receiver.recv_public_parameters()
    }

    pub fn send_commitments<CS: CommitmentScheme>(
        conn: &impl ProtocolConnection<CS>,
        public_parameters: &CS::PublicParameters,
        ranks: &[u8],
        can_move: &[bool],
    ) -> (Vec<CS::Randomness>, Vec<CS::Randomness>) {
        debug_assert_eq!(ranks.len(), can_move.len());

        let len = ranks.len();
        let mut rank_comm = Vec::with_capacity(len);
        let mut rank_rand = Vec::with_capacity(len);
        let mut move_comm = Vec::with_capacity(len);
        let mut move_rand = Vec::with_capacity(len);

        for i in 0..len {
            let rank = CS::Value::from(ranks[i]);
            let movement = CS::Value::from(can_move[i] as u8);

            let (c_rank, r_rank) = CS::commit(public_parameters, &rank);
            let (c_move, r_move) = CS::commit(public_parameters, &movement);

            rank_comm.push(c_rank);
            rank_rand.push(r_rank);
            move_comm.push(c_move);
            move_rand.push(r_move);
        }

        conn.send_commitments(&rank_comm);
        conn.send_commitments(&move_comm);

        (rank_rand, move_rand)
    }

    pub fn prove_correct_ranks<CS: CommitmentScheme>(_conn: &impl ProtocolConnection<CS>) {}

    pub fn prove_correct_movement<CS: CommitmentScheme>(_conn: &impl ProtocolConnection<CS>) {}

    pub fn prove_matching_rank_and_movement<CS: CommitmentScheme>(
        _conn: &impl ProtocolConnection<CS>,
    ) {
    }
}

pub mod verifier {
    use crate::commitment::CommitmentScheme;
    use crate::protocol::ProtocolConnection;

    pub fn send_public_parameters<CS: CommitmentScheme>(
        conn: &impl ProtocolConnection<CS>,
        public_parameters: &CS::PublicParameters,
    ) {
        conn.send_public_parameters(public_parameters);
    }

    pub fn recv_commitments<CS: CommitmentScheme>(
        conn: &impl ProtocolConnection<CS>,
    ) -> (Vec<CS::Commitment>, Vec<CS::Commitment>) {
        (conn.recv_commitments(), conn.recv_commitments())
    }

    pub fn verify_correct_ranks<CS: CommitmentScheme>(_conn: &impl ProtocolConnection<CS>) {}

    pub fn verify_correct_movement<CS: CommitmentScheme>(_conn: &impl ProtocolConnection<CS>) {}

    pub fn verify_matching_rank_and_movement<CS: CommitmentScheme>(
        _conn: &impl ProtocolConnection<CS>,
    ) {
    }
}

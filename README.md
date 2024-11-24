# stratego-p2p

A peer-to-peer implementation of Stratego that uses commitment schemes to keep pieces secret, while still being able to
detect whether the other player is cheating.

## Explaining the protocol

The protocol uses commitments to obscure the actual value of each piece, while ensuring that the player is not able to
cheat by changing the ranks of their pieces after setup. Each piece is represented by two commitments:

1. `c_r`, a commitment to the piece's rank.
2. `c_m`, a commitment to a boolean value, representing whether the piece is able to move.

When a piece moves, the second commitment is opened to the opponent to prove that this is allowed. When two pieces
battle, each player opens the first commitment for their piece to the other player to reveal the outcome of the battle.

### Setup phase

In the setup phase, each player commits to the board setup (i.e. the list of `c_r` and `c_m` values) they have chosen,
and send the values to the other player. The first player then proves to the second player that their board setup is
correct. Afterward, the roles are flipped.

`P` is the proving player and `V` is the verifying player.

First, `P` must show that they have committed to the correct ranks. This is done over `n` rounds of the following,
where `n` is a security parameter to which the parties have agreed.

1. `P` chooses a random permutation `p`. For each rank commitment `c_a = C(a, r)`, `P` computes `c_a' = c_a * C(0, r')`.
   `P` permutes the order of the blinded rank commitments using `p`, and sends the new list to `V`.
2. `V` chooses whether to make `P` reveal (1) the permutation and blinding factors or (2) the values inside the new
   rank commitments.
3. If `P` must reveal the permutation and blinding factors, `P` sends `p` and the list of blinding factors `r'` to `V`.
   `V` checks that applying the permutation and blinding factors to the original rank commitments yields the new rank
   commitments.
4. If `P` must reveal the values inside the new rank commitments, `P` sends the list of added randomness values `r + r'`
   and the list of ranks `a` to `V`. `V` checks that `C(a, r + r') = c_a'`.

Then, `P` must show that they have committed to the correct movement values (0 or 1). This is done over `n` rounds of
the following.

1. `P` chooses a random permutation `p`. For each rank commitment `c_m = C(CanMove(a), r)`, `P` computes
   `c_m' = c_m * C(0, r')`. `P` permutes the order of the blinded movement commitments using `p`, and sends the new list
   to `V`.
2. `V` chooses whether to make `P` reveal (1) the permutation and blinding factors or (2) the values inside the new
   movement commitments.
3. If `P` must reveal the permutation and blinding factors, `P` sends `p` and the list of blinding factors `r'` to `V`.
   `V` checks that applying the permutation and blinding factors to the original movement commitments yields the new
   movement commitments.
4. If `P` must reveal the values inside the new movement commitments, `P` sends the list of added randomness values
   `r + r'` and the list of ranks `a` to `V`. `V` checks that `C(CanMove(a), r + r') = c_a'`.

Finally, `P` must show that the movement commitments match the rank commitments. This is done over `n` rounds of the
following.

1. `P` chooses a random permutation `p`. For each rank commitment `c_a = C(a, r)` and movement commitment
   `c_m = C(CanMove(a), r')`, `P` computes `c = c_a * c_m * C(0, r'')`. `P` permutes the order of the commitments using
   `p`, and sends the list to `V`.
2. `V` chooses whether to make `P` reveal (1) the permutation and blinding factors or (2) the values inside the
   commitments.
3. If `P` must reveal the permutation and blinding factors, `P` sends `p` and the list of blinding factors `r''` to `V`.
   `V` checks that applying the permutation and blinding factors to the product of the rank and movement commitments
   yields the commitments `c`.
4. If `P` must reveal the values inside the new commitments, `P` sends the list of added randomness values
   `r + r' + r''` and the list of ranks `a` to `V`. `V` checks that `C(a + CanMove(a), r + r' + r'') = c`.

### Play phase

> TODO: Describe the play phase.

# stratego-p2p

A peer-to-peer implementation of Stratego that uses advanced cryptography to keep pieces secret, while still being able
to detect whether the other player is cheating.

## Explaining the protocol

The protocol uses commitments to obscure the actual value of each piece, while ensuring that the player is not able to
cheat by changing the ranks of their pieces after setup. Each piece is represented by two commitments:

1. A commitment to the piece's rank.
2. A commitment to a boolean value, representing whether the piece is able to move.

When a piece moves, the second commitment is opened to the opponent to prove that this is allowed. When two pieces
battle, they each open for first commitment to the other player to reveal the outcome of the battle.

### Setup phase

In the setup phase, each player commits to the board setup they have chosen, and send the values to the other player.
The first player then proves to the second player that their board setup is correct. Afterward, the roles are flipped.

`P` is the proving player and `V` is the verifying player.

> TODO: Write the setup steps.

### Play phase

> TODO: Describe the play phase.

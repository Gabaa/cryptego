# cryptego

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

First, `P` must show that they have committed to the correct ranks. This is done by performing the proof described in
the [Proof of Shuffled Commitment Values](#proof-of-shuffled-commitment-values) section for the list of rank
commitments.

Then, `P` must show that they have committed to the correct movement values (0 or 1). This is done by performing the
proof described in the [Proof of Shuffled Commitment Values](#proof-of-shuffled-commitment-values) section for the list
of movement commitments.

Finally, `P` must show that the movement commitments match the rank commitments. This is done by homomorphically
multiplying the rank commitments with the movement commitments, and then performing the proof described in
the [Proof of Shuffled Commitment Values](#proof-of-shuffled-commitment-values) section for the resulting list of
commitments.

#### Proof of Shuffled Commitment Values

The proof is used multiple times during setup. It proves that `P` has committed to the correct set of values, but does
not reveal which pieces correspond to which commitments.

Preconditions:

- `P` and `V` agree on a security parameter $n$.
- `P` knows a list of values $A$. `V` knows the values, but not the order of those values.
- `P` knows a list of random values $R$.
- `P` and `V` both know a list of commitments $C$ where $C[i] = E(A[i], R[i])$.

```mermaid
sequenceDiagram
    participant P as Prover
    participant V as Verifier
    loop n times
        note over P: Choose a random permutation *p* of m values.
        note over P: Make a list R' with length m:<br>R'[i] = uniform random value in [0, q - 1].
        note over P: Make a list C' with length m:<br>C'[p[i]] = C[i] * E(0, R'[i])
        P ->> V: C'
        note over V: Choose a random bit e.
        V ->> P: e
        alt e = 0
            P ->> V: p, R'
            note over V: Verify that C'[p[i]] = C[i] * E(0, R'[i])
        else e = 1
            note over P: Make a list A' with length m:<br>A'[p[i]] = A[i]
            note over P: Make a list R'' with length m:<br>R''[p[i]] = R[i] + R'[i]
            P ->> V: A', R''
            note over V: Verify that C'[j] = E(A'[j], R''[j])
        end
    end
```

### Play phase

In the play phase, the player in turn can reveal commitments as necessary. When moving a piece, the move commitment is opened (if it has not already been opened). When moving a Scout more than one space, or when battling, the rank of the piece is revealed. The non-active player must verify that the commitment is valid and that the value is allowed (e.g. that an unmovable unit is moved).

## Architecture (informal)

```mermaid
block
    columns 2

    User(("User")):2
    space:2
    
    UI:2
    space:2
    
    GameState:2
    space:2

    Protocol
    Model
    space:2

    Transport
    Commitment
    space:2

    Peer(("Peer")):2

    User --> UI
    UI --> GameState
    GameState --> Protocol
    GameState --> Model
    Protocol --> Commitment
    Protocol --> Transport
    Peer --> Transport
    Transport --> Peer
```

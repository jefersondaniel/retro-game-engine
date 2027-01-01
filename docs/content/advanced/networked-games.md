+++
title = "Keeping Two Games In Step"
weight = 45
+++

In [Play with a friend](@/tutorials/play-with-a-friend.md), each
player moves one character. If the other game draws it a little
late, nothing breaks.

Now put a coin between them. Both players reach it at almost the
same time.

On your screen, you got there first. On your friend's screen, they
did. Both games add a point.

The connection can be working perfectly and you still have two
different scores.

You need a rule for **who decides what happened**. Two common
ways to build that rule are to send the state of the game or to
send the players' inputs.

`rge-net` carries the bytes for either approach. The choice and
the rules belong to your game.

## Send The State

A game's **state** is everything you need to know to continue
playing. For the coin, that includes where it is, whether it is
still there, and each player's score.

Choose one game to decide who gets the coin. Call it the **host**
of the match. This is a job your game gives one player. It is
independent of which side offered the network connection.

The other game sends what its player is doing. The host runs the
rules for both players and sends back what happened.

```text
player 2              host
   |                   |
   |-- walks right --->|
   |                   | runs the
   |                   | rules
   |<-- coin gone, ----|
   |    score 0-1      |
```

Only the host awards the point. Both games can draw the coin
disappearing and the score going up when they learn the result.

For two friends, letting one computer decide may be enough. Its
player has a shorter wait for their own actions. They also control
the computer that decides the result. A competitive game may need
a separate server that both players trust.

### What to send

Start with a small, complete description of the world at a numbered
moment. This is often called a **snapshot**.

For example, the host might send the round number, the update
number, both players' positions, a list of which coins remain,
and both scores.

If that fits in a datagram, a later snapshot can put everything
right after a lost one. Include the score in later snapshots too.
If you only say “add one point” once, losing that update leaves
the score wrong.

Use messages for decisions you need in order, such as choosing
the level or agreeing that both players are ready. Remember that
a message and a datagram can arrive in either order.

See [Designing a datagram](@/concepts/networking.md#designing-a-datagram)
for lengths, numbering, and checks.

### Why the other player jumps around

The host might send a position every 50 milliseconds. Your screen
might draw three frames between two positions. And the network
can deliver one update late and the next one early.

You can make movement smoother by drawing a little behind the
latest time you know. Keep a few recent positions and draw the
character partway between two of them.

For example, the character was at x = 100 and then x = 110.
Halfway between those moments, draw it at x = 105.

This is **interpolation**. It trades a little delay for smoother
movement. Use the numbered positions for the rules and the
interpolated position for drawing.

A further step is to move your own character immediately, before
the host answers. If the host disagrees, correct the position.
That is **prediction**. It makes the controls feel quicker, but
you need a plan for the corrections.

Read [Snapshot Interpolation](https://gafferongames.com/post/snapshot_interpolation/)
for illustrations of how the spacing between updates affects
movement.

## Send The Inputs

There is another possibility. Give both games the same starting
world. Tell each one exactly what both players pressed at each
step. Have both run the same rules.

If they always get the same result, there is no need to keep
sending the positions of every moving thing.

A **step** is one turn of the rules. You might run 60 steps per
second. Step 120 has the same meaning on both computers, even
if one computer draws twice as many pictures.

The games agree on the starting state, the level, the rules,
the starting state of any random number generator, and which
player is which.

Then they exchange inputs.

| Step | Player 1 | Player 2 |
| --- | --- | --- |
| 120 | Right | Left |
| 121 | Right | Left |
| 122 | Right and jump | No buttons |
| 123 | Right | No buttons |

Both games feed the same row to the same step. If both players
touch the coin at step 122, the rules need to decide the tie the
same way on both computers.

This is called **deterministic** simulation. Starting from the
same state and giving it the same inputs must always produce
the same next state.

### What if an input is late?

Imagine it is time for step 122. You know your own buttons.
Your friend's input for that step is still on the way.

There are two common answers.

### Wait a little

Agree to use each input a few steps after the player presses
the button.

For example, with three steps of input delay, a button pressed
at step 119 belongs to step 122. At 60 steps per second, this
gives the input about 50 milliseconds to travel.

At step 122, use both players' inputs for 122. If one is still
missing, stop advancing the rules. Keep drawing and polling
the link. Ask for the missing input again.

Give that wait a time limit. Remember `ctx.time.elapsed()` when
the wait begins and compare it with the value in later frames.
The step counter has stopped, so it cannot measure the wait.

For example, after five seconds you might offer to leave the
match. Choose a wait that suits your game.

Outside the browser the link can keep answering on its own
thread even if the other game is stuck or paused. Waiting for
`Event::Closed` alone could leave both players waiting forever.

Running the rules only when both inputs are present is often
called **lockstep**.

The advantage is that you never have to undo a step. The cost
is that the player feels the delay in their own controls, and
an unusually late input can still stop the action.

Let both games know how to fill the first few steps before any
delayed inputs are due. For example, agree that both players
start with no buttons held.

Read [Deterministic Lockstep](https://gafferongames.com/post/deterministic_lockstep/)
for a closer look at the inputs and the wait.

### Guess, then correct the guess

You can run step 122 without waiting. Guess that your friend
kept holding the same buttons as in step 121.

Keep a copy of the world from before that step.

Suppose you are about to run step 126 when the missing input
arrives. Your friend actually let go of Left at step 122.

1. Restore the world from just before step 122.
2. Run step 122 with the actual input.
3. Run steps 123, 124, and 125 again, using the best inputs
   you have for each.
4. Draw the corrected world and continue with step 126.

This is **rollback**. When the guess was right, there is nothing
to redo.

The player can act without waiting for every input to arrive.
The price is keeping past states and inputs, doing extra work
when a guess was wrong, and sometimes showing a correction.

You can combine a little input delay with rollback to reduce
how often you have to guess.

The [GGPO introduction](https://www.ggpo.net/) explains why
predicting inputs and replaying a few steps can make a game
feel more responsive.

## What The Engine Gives You

The engine calls `Game::frame`. You get elapsed time in `ctx.dt`,
the host's pacing in `ctx.time.pacing()`, the player's controls
in `ctx.input`, and the renderer and audio system for presenting
the result.

There is no automatic fixed-step loop, input history, state copy,
prediction, or rollback. The link has no idea where step 122 is.

Two existing techniques are the starting point.

### Run your rules in fixed steps

[Fixed-step simulation](@/advanced/time-and-simulation.md) shows
how to accumulate elapsed time and run steps of the same length.

On a screen with a variable frame rate, a call to `frame` can run
zero, one, or several steps. A fixed-paced host such as libretro
can give you one step per call at its emulated rate.

Give the steps their own counter. A display frame number on one
computer cannot tell you which step the other computer has reached.

Keep a button press until a step consumes it. Keep a held button
for each step it applies to. When replaying, use the recorded
inputs for the step. Reading today's keyboard would change the
past.

The fixed-step example limits how much work it does after a long
pause. In an online game, also decide how the two players will
catch up. Skipping a numbered step that the other game ran can
leave the worlds different.

### Keep the world easy to copy

[Quick-save and rewind](@/advanced/state-snapshots.md) shows how
to separate the rules' state from the things used to draw and
play sounds.

For rollback, keep recent copies of the rules' state in memory.
Include timers, the current step, and the current state of the
random number generator.

Leave sprite IDs, playback handles, and the network link out of
the copy. Restoring the world must not rewind the network or
send the same packet twice.

Give the history a limit. If you keep eight steps and a correction
arrives twelve steps late, the state you need is gone. Decide
whether to wait earlier, ask for a fresh state, or stop the match.

### Take care with sounds and other effects

Suppose the guessed input made a player collect a coin. You played
the sound. Then you replayed the step and found that the other
player got there first.

You cannot take back the sound.

Keep a record of which effects you have already played, or wait
until the inputs are known before playing an effect that would
be confusing to get wrong. Save results and award permanent
rewards only when the game has settled on them.

## Getting Inputs To The Other Game

A datagram can carry more than the newest step.

For example, send steps 120 through 123 together. Next time send
121 through 124. A single lost datagram then need not lose an
input.

Store inputs by player and step. If step numbers start over each
round, include the round number in every input datagram and every
request for a missing input. Ignore inputs from other rounds.

Ignore a second copy of the same input. An older datagram from the
current round can still fill a hole.

If all four copies of an input get lost, later datagrams in
this example no longer contain it.

Keep a short history of inputs you sent. Let the other game
ask for a missing step by number and send it again. If the
input is too old to recover, ask for a fresh state or end
the match.

Use the same [time limit on a wait](#wait-a-little) when you
run out of steps you can safely predict.

Limit how far into the past and future you accept an input. A
stranger's step number must never make your game allocate a list
of a billion missing steps.

Ordered messages are another option for inputs. They make recovery
simpler, but one missing message can delay all the inputs behind
it.

## Which Should I Start With?

| Your game | A useful first approach |
| --- | --- |
| Two friends exploring a small world | Let one player decide the shared state and send snapshots. |
| A turn-based game | Exchange ordered moves and check whose turn it is. |
| A fighting game | Start with numbered inputs and a small delay if you can replay the rules exactly. Try rollback next. |
| A game with many objects and rules that repeat exactly | Try numbered inputs with a small delay. |
| A game where a few steps of control delay spoil the play | Investigate rollback after you can replay the rules exactly. |

For a fighting game, sending each character's position alone
leaves a hard question. Did the attack land before the other
player blocked? Both games need to agree on the order of those
actions. Numbered inputs give them something to replay.

If you cannot make the rules repeat exactly, let one game
decide hits and send the resulting state.

Before writing rollback, try this experiment without a network.

1. Record the starting state and a few hundred steps of inputs.
2. Run them twice. Compare the world after every step.
3. Save a copy partway through. Restore it and replay the rest.
4. Try the same recording on the different kinds of computers
   that will play together.

If a step differs, find the first difference. Check the order
you visit objects, random numbers, floating point calculations,
and anything that depends on a clock or on a file finishing
loading.

A fixed step alone cannot guarantee identical results across
machines. It is much easier to find that out with a recording
than while trying to diagnose a network connection.

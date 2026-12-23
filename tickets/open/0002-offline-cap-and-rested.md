---
id: "0002"
title: How long away time counts, and Rested
type: design-decision
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: decision
completed:
---

# 0002 — How long away time counts, and Rested

## Context

An idle game keeps working while the player is away, up to a cap. The
rules credit away time with `Command::Away { seconds }`, cap it at
`tuning.core.offline_cap` and bank what is beyond the cap as **Rested**
(our name for a sleep bonus: +50% skill gain while it lasts)
([`docs/architecture.md`](../../docs/architecture.md) §4.2, §10.4, §10.7,
§17 D01). The proposal is in
[`docs/design/actions-and-time.md`](../../docs/design/actions-and-time.md).

**Work proceeds on the default** below: tickets 0206 (away time) and
0204 (the time loop) read the cap from `tuning/core.ron`, so an answer
changes data, not code.

**Partly decided** (Nick, 2026-12-22, ticket 0224): Rested gives +50% for up
to 8 hours, not double for 5. Still open: the 12 hour cap, how fast Rested is
earned (now 1 minute for 6 with the best bed) and whether a bed is needed.

## Nick input

**Decision.** Asked with the `ask-nick` skill:

### How much away time counts, and what happens to the rest?

**A. A 12 h cap, the rest becomes Rested — like Melvor Idle plus the MMO's sleep bonus** *(default)*
How it works there: Melvor simulates up to 24 h offline (12 h before an
update); the MMO banks "sleep bonus" time that doubles skill gain while
it lasts. How it would feel here: check in twice a day and lose nothing;
a weekend away still pays out as hours of +50% gain when you return.

**B. A 24 h cap, no Rested — like Melvor Idle today**
One daily check-in loses nothing. Simpler, but a long absence just stops.

**C. No cap — like Idle Clans or Kittens Game (whole absence counted)**
Nothing is ever wasted, but a month away fills the bank at once and the
away summary becomes huge; catch-up time on the web grows with it.

**D. An 8 h cap that upgrades buy longer — like IdleOn's AFK gains**
Gives coins a long-term use; early players lose more time.

**My recommendation:** A — Nick wants the depth of the MMO in an idle
game; Rested is the MMO's own answer to "I was away", and 12 h keeps a
twice-a-day rhythm.

Sub-questions only if A: accrual (default **1 min of Rested per 6 min
beyond the cap**), and whether a bed is
needed to earn it (default **yes**, a bed station from the Homestead).

**Or describe your own.**

## Scope

**In:**
- Ask; record the answer in `docs/design/actions-and-time.md` (Decided,
  Nick's words, the rule set); update `docs/design/README.md`'s table.
- If the answer differs from the default: change `offline_cap` and the
  Rested numbers in `crates/game/files/content/tuning/*.ron` and in
  tickets still open that quote them (0206, and T41 in
  `docs/plan/build-plan.md`).
- The GDD's offline part (private, `content-change`) if the answer
  reshapes it.

**Out (do not do):**
- Code changes; the bots tune the numbers later (`[tune]`).

## Implementation steps

1. Ask with `ask-nick`; record per its *Recording the answer*.
2. Edit the tuning data and the open tickets the answer changes.

Estimated size: about 80 changed lines.

## Acceptance criteria

- [ ] `docs/design/actions-and-time.md` says `Decided:` with Nick's words and the cap, Rested cap and accrual as numbers.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- None (the away properties of 0206 read the cap from tuning).

## Completion notes

*(Filled in by the session that completes the ticket.)*

# ADR-0003: The rules are a pure turn-rules crate, and time is a command

- **Status:** Accepted
- **Date:** 2026-12-19
- **Related tickets:** 0001, 0201, 0204

## Context

An idle game's rules must give the same result live, offline, in a test,
in a bot run and after a save and load. Shuyi Engine supports this with
`shuyi_core::turn::TurnRules`, `SimRng` and `state_hash`, and its grid
template fences a pure rules crate with a clippy list and a layers test.
This game has no map, and the engine has no rules template for a game
without one yet (engine ticket 3746). Dozens of tickets will grow the
rules at once, so their files must not collide.
([`docs/architecture.md`](../architecture.md) §0, §1, §3, §7.)

## Decision

1. `crates/rules` (package `tarrowby-idle-rules`, lib `rules`) holds every
   rule. It depends on `shuyi-core` and `shuyi-assets` only, under the
   grid template's `clippy.toml` and `tests/layers.rs` copied by hand,
   and is named in `shuyi.ron`'s `rules:`.
2. `Sim { content, world }` implements `TurnRules`; the state changes
   only through `Command`s, and time passes only through `Advance`,
   `Away` and `CatchUp`.
3. Ticket 0201 declares every command, event, state part, content kind
   and time hook as compiling stubs; later tickets edit only their own
   files plus one-line appends to five shared files.

## Consequences

- Live play, away play, bots, replays and tests all run the same code.
- No clock, I/O, float or unseeded randomness can enter the rules; the
  game crate owns the wall clock and storage.
- The stub skeleton is large up front, but later tickets parallelise.
- When engine 3746 lands, the hand-copied fence is replaced by the
  engine's template.

## Alternatives considered

- **Rules inside `crates/game`** — no fence; the clock and floats leak in.
- **One crate per system** — many crates for one state; cross-system
  rules (modifiers, the time loop) get awkward.
- **Systems as ECS** — no need for entities; the state is one save-shaped
  struct.

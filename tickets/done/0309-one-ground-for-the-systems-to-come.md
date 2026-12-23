---
id: "0309"
title: One ground for the systems to come
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0231"]
nick_input: none
completed: 2026-12-22
---

# 0309 — One ground for the systems to come

## Context

Fourteen pieces are built side by side next (tickets 0310 to 0379). What
several of them need is built once, first, so that they fit together when they
are joined (ADR-0015).

## Nick input

None. Three defaults of the design docs come into the game here, and Nick may
change each: the bank opens with 64 slots (`economy.md` §3); the skill curve is
set for the hours of `skills.md` §2; "2% faster" is 2% more jobs an hour.

## Scope

**In:** the one list of lasting bonuses and who reads it; projects, stations
of several grades and the loads that burn in them; errands that go back to the
work before; the body's slots, worn armour and what worn things give; things
that help at home, and chests; the records; sums in content templates; a
layout of its own for a page's tab; one Upgrade tab for several trades; a mark
on a page of the sidebar where something waits; empty places for the systems
to come; the skill curve; 64 bank slots.

**Out (do not do):** any item, recipe or station that uses them (their pieces),
any new page.

## Acceptance criteria

- [x] Any split of a day, live or away, gives one world, with a load burning, a
  project half built, an errand under way and a ring on (`tests/ground.rs`).
- [x] A save in the middle of all that comes back whole, and one from before
  loads as the world it was.
- [x] What goes in a load comes out of it or back.
- [x] All gates in the `run-gates` skill pass.

## Completion notes

- The rules are `projects.rs`, `home.rs`, `records.rs`, `gear.rs`, `mods.rs` and
  `work::once`; ADR-0015 says why they are one.
- A review before the pull request changed three things: a station with an
  empty room comes back from a save as the world it was; a load whose inputs
  want the same thing is as large as it can be, where it was refused; and the
  guide's goal of buying bank slots counts slots bought when the bank opened
  with 32.
- `cargo run -p tarrowby-idle --example worth` lists goods whose price is off for
  the time they take. It is a help for writing content, and no gate.
- A world saved before keeps the bank slots it has.

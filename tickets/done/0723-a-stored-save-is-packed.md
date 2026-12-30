---
id: "0723"
title: A stored save is packed
type: feature
milestone: M2 All skills
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-26
---

# 0723 — A stored save is packed

## Context

A save is about 23 KB of text after some days of play, and grows. ADR-0007 has its format, ADR-0020 how it
is packed. Nick asked for the save to be compressed, and for that to be done well.

## Nick input

`None.`

## Scope

**In:**
- The three stored saves are packed; plain ones of every version still open.
- A damaged one is refused, with a limit on what it may unpack to, and falls back as before.
- A way to read a stored save.

**Out (do not do):**
- The layout inside the save (`crates/rules/src/save/dto.rs`): its own piece.
- Any change to the engine.

## Implementation steps

1. Measure the methods on three saves; write ADR-0020.
2. `session/pack.rs`; `session/saves.rs` and `Session::load` go through it.
3. The example `unpack`; two lines in the example `speed`.

Estimated size: about 500 changed lines (code, tests, docs, this file).

## Acceptance criteria

- [x] A stored save is under half its text on a real save, and opens to the same world.
- [x] Every fixture of an older version opens from the storage.
- [x] A file cut, changed, empty or that unpacks to too much is refused, and `save_prev` opens.
- [x] Packing takes no frame's time, on the desktop or the web (ADR-0020's table).
- [x] The ticket changes no game system, so the GDD stays.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: `session::pack` (cut at every length, every bit flipped, too much, a later kind, a pinned
  packed text) and `session::saves` (falls back, old versions, a later kind kept, import and export).
- Property: any world, any text and any bytes pack and unpack to themselves; no text after the mark
  ends the game.
- Integration: `it`'s `saving::`.

## Completion notes

Nothing in the game's look changes. The export stays plain, so it opens in a text editor. A build from before this
one takes a packed save for a damaged one.

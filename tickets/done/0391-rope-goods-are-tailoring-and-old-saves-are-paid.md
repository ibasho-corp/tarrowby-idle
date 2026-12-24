---
id: "0391"
title: String and rope are Tailoring work, and old saves are paid for what went
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-23
---

# 0391 — String and rope are Tailoring work, and old saves are paid for what went

## Context

Ropemaking made fifteen things, of which four were used by another trade.

## Nick input

Decided (2026-12-23), on Ropemaking: "where do u see ropemaking coming into
play? could be potential to cut it".

## Scope

**In:** string, cord, rope and the net bag are Cloth tailoring work, first on the Cloth
tab; string opens at Herb picking 5 as before, and Tailoring with it. Eleven goods
are cut. Content can say `gone: [(item, value)]`: a save that has some is paid
what they sold for, once, with a line in the log. Skills renamed onto one skill
leave it the higher level and are told of.

**Out (do not do):** halters, nets and ladders for the ranch, fishing and wayfaring: with those systems.

## Acceptance criteria

- [x] Nobody waits longer for a string than before.
- [x] Every stack of a cut good is paid at its own quality and rarity, once.
- [x] Nothing else of an old save is lost.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/saves/main.rs`: levels joined, items paid once.
- `crates/game/tests/cloth.rs`.

## Completion notes

A bowstring is Bowcraft's own (flax or nettles) and boats take cord tarred from
linden bast, so neither ever needed Ropemaking.

---
id: "0613"
title: A pair is made from either of the two
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0613 — A pair is made from either of the two

## Context

Nick had a rooster and four hens and found no way to breed them. *Pair* was on the
sheet of a female alone; he had the rooster picked, whose sheet said nothing of it.

## Nick input

`None.`

## Scope

**In:**
- *Pair* on the sheet of a female, of a male, and of their pen.
- The pen says that a pair can be made, with how many young and when, or what lacks.
- The room there is for young, and how to make more, before a pair is made.
- Three goals at the end of the guide: a pen, a hen and a rooster, a pair.
- An empty pen says how an animal is moved to it.

**Out (do not do):**
- What a pair brings, and its times.

## Acceptance criteria

- [x] A pair is made by clicks from the pen, from the hen and from the rooster.
- [x] With two of four places free and up to three young, the page says so before.
- [x] The guide leads a new ranch to its first pair, and asks nothing of one who bred.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Rules: `tests/ranch.rs`.
- Integration: `tests/it/ranch.rs`, `tests/it/opening.rs`.

## Completion notes

- The other actions between two things were looked at: the wishbone's own words say
  how it is used, and wearing, drinking and loading are begun from the thing.

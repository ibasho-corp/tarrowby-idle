---
id: "0776"
title: "The game's text follows the writing guide"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-31
---


# 0776 — The game's text follows the writing guide

## Context

Every text a player reads was checked against a writing guide: a line names what it
is about, has the form of its place, and the game has one word for each thing. About
450 texts didn't.

## Nick input

None open: Nick approved the list of changes.

## Scope

**In:** the texts of the list; one word for one thing (Drops, Trader, Station); the ways
to fight are Balanced, Aggressive and Defensive; an animal's numbers are Amount, Goods
quality and Growth (a tamed creature's is Strength); what lasts is "permanent"; a camp
chest has a hint of its own; Auto-Sell's button names the quality ("Auto-Sell < Q30");
the guide in `docs/design/naming.md` §5.

**Out:** Title Case on every heading and label. Ids and text keys keep their names.

## Notes

- "Goods quality" and not "Quality": "Best quality" of an animal's goods stands under it.
- A few texts are shorter than in the list, to fit where they stand.
- Names of skills an old save had (`was.*`) stay as they were.

## Acceptance criteria

- [x] Every text of the list says the new words, or shorter ones that fit.
- [x] No text leaves its box (`it fits::`).
- [x] A test finds the dropped words (`it names::`).

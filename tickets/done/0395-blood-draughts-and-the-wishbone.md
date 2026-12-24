---
id: "0395"
title: Blood draughts and the wishbone
type: feature
milestone: M2 systems
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0333", "0334"]
nick_input: none
completed: 2026-12-24
---

# 0395 — Blood draughts and the wishbone

## Context

A great beast should be worth something to every craft, not to fighters alone
(`docs/design/combat.md` §10, `docs/design/quality.md` §7).

## Nick input

None asked. By his ruling the wishbone stops at Masterwork.

## Scope

**In:** eight kinds of blood, a draught of each, drinking one; the wishbone, using it on a
thing in the bank; the banner's line, news, away report, docs and the GDD.

**Out (do not do):** any other potion; a wishbone for a stack.

## Acceptance criteria

- [x] A draught helps its skill alone, runs only in its work, and is the same live, away,
  cut anywhere and loaded again.
- [x] More of the same adds its time; another kind replaces it after a yes.
- [x] A wishbone raises one single thing one tier, never past Masterwork, never a locked
  one, and is used up once.
- [x] A wishbone is never sold and never lost to a full bank, nor is anything else a great
  beast leaves.
- [x] No use of one brings in more than a week's work.
- [x] All gates in the `run-gates` skill pass.

## Completion notes

- A draught's quality changes nothing; its tier makes it last longer, as a rare meal does.
- Shown as an **elixir**: "draught" is a British spelling. The data keeps `draught`.
- The herbs are ones the kitchen and the salves use already; no new thing to gather.
- GDD: part 03 updated.

### For the next playtest

- Whether 8 levels for 12 hours is worth hunting a certain beast for.
- Whether one wishbone in about three weeks is right.

---
id: "0331"
title: Great beasts, alphas, bounties and fighting styles
type: feature
milestone: M2 systems
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0309"]
nick_input: none
completed: 2026-12-23
---

# 0331 — Great beasts, alphas, bounties and fighting styles

## Context

With six places to fight in (0330), a fighter needs reasons to come back to
each (`docs/design/combat.md` §3, §10, §13).

## Nick input

None asked. Defaults Nick may change: a bounty pays the moment it is done, with
no button; a great beast is back 20 hours after it fell, and the first win gives
2% more damage for good.

## Scope

**In:** five great beasts that keep their wounds between bouts; alphas; three
bounties and their swap; the Onslaught and Guard styles; the Bounties tab; the
away report's lines; a fighter among the pacing bots.

**Out (do not do):** focus, stances, special moves, archery in a fight, recipe scraps.

## Acceptance criteria

- [x] A great beast heals 1% a minute while it is left, keeps its wounds through a
  save, is back after 20 hours and gives its 2% once.
- [x] Bounties are never two of one creature nor of a closed place, and pay once.
- [x] A style changes both sides' numbers and trains its own skill.
- [x] All gates in the `run-gates` skill pass.

## Completion notes

The bots' fighter fells the Grey Matriarch on day 2, Saltmaw on day 3 and the
Mossback Chieftain on day 6.

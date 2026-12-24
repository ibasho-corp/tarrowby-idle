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

None asked at first. On 2026-12-23 Nick had the bounties removed again
(`docs/design/combat.md` §13).

Defaults Nick may change: a great beast is back 20 hours after it fell, and the
first win gives 2% more damage for good.

## Scope

**In:** five great beasts that keep their wounds between bouts; alphas; the
Onslaught and Guard styles; the Great beasts tab; the away report's lines;
a fighter among the pacing bots.

**Out (do not do):** focus, stances, special moves, archery in a fight, recipe scraps.

## Acceptance criteria

- [x] A great beast heals 1% a minute while it is left, keeps its wounds through a
  save, is back after 20 hours and gives its 2% once.
- [x] No bounties are left: they were built here and removed on 2026-12-23, and a save
  that holds some loads without them.
- [x] A style changes both sides' numbers and trains its own skill.
- [x] All gates in the `run-gates` skill pass.

## Completion notes

Bounties (a board of three, their swap and their tab) were part of this ticket. They
reached `main` in the pull request of the rules (#72) and were removed in the one of the
pages (#73).

The bots' fighter fells the Grey Matriarch on day 2, Saltmaw on day 3 and the
Mossback Chieftain on day 6.

---
id: "0603"
title: "Tune the slice's pace: a way out with no tool, the first hour, rests"
type: tuning
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["0211"]
nick_input: decision
completed:
---

# 0603 — Tune the slice's pace: a way out with no tool, the first hour, rests

## Context

What the pacing bots (0602) measured on the public stand-ins, 20 seeds,
7 days, and numbers to try. Each row was measured with 0211 stood in for
by heads that stack, laid over the game's files with `--over`. The first
three rows were tried one on top of the other, the last five together on
top of them. Nothing here is decided.

| Try | From | To | What it moved (p50) |
|---|---|---|---|
| Trader sells the four basic tools, QL 10 (since 0211 it sells the hammer and the knife at these prices, and gives a crude hatchet and pickaxe, QL 5, for nothing) | none | hatchet, pickaxe 1s 50c; hammer 1s 20c; carving knife 1s | a focused woodcutter or miner no longer locks: idle at the screen 67% → 8% |
| `stamina` a felling, a mining attempt | 1.5, 2 | 0.6 (the design's "heavy") | miner's rest at the screen 47% → 23% |
| `wear` of felling and mining (gone since ticket 0231: nothing breaks) | 0.02 | 0.008 | casual's idle while away 46% → 24% |
| Starting skills | 5, 5, 3, 3, 3 | 5.7, 5.7, 3.7, 3.7, 3.7 | with the four rows below, the casual's first whole point 11m34s → 4m07s |
| `headroom` | 1.0 at 0, 0.5 at 50, 0.25 at 70, 0.06 at 90 | 1.4 at 0, 1.0 at 10, 0.7 at 20, 0.35 at 50, 0.13 at 70, 0.03 at 90 | woodcutting 10 in 17 min, 50 in 12h, 70 in 43h; 89 after a week |
| Body `rest` | 4m | 2m | counted in the rows around it |
| `ql_from_skill`, `ql_cap_make` | 1 at 0; 5 at 0 | 8 at 0, 26 at 20; 12 at 0, 30 at 20 | the chain's first QL 20 tool, day 5 → day 2 |
| Blacksmithing for the hatchet head, the pickaxe head | 5, 8 | 4, 6 | the chain's pickaxe head opens on day 1 → 1h14m |

Not fixed by any number: after about the first day nothing opens but a
skill's next ten. That is content, and the packs of M2 bring it.

Since 0223 (the characteristics' curves), measured again with 0226: Woodcutting
50 at 8h59m and 70 at 1d01h, Mining 70 at 1d02h, each a little under its
target's floor (10h, 1d03h, 1d03h).

Seen in review of 0231, over 1,000 weeks of the casual bot, and not fixed:

- With 3 free slots or fewer and no coins for more, `tidy` in `bots.rs` sells
  the biggest stack, which can be the ore just mined for a tool; the bot mines
  it again, for days (seeds 294, 601 and 804). Leaving out what it got last
  still left 2 weeks stuck in 1,000.
- Only the chain bot upgrades, so the casual's `tool_ql.20` can't come from
  upgrading: give the casual a turn at it, or read that target as not measured.
- Gear is kept up once 1 quality is lost. That is a tenth of a quality 10 tool,
  so the switch does little for a new gatherer: a share of the quality would
  help weak tools. It is Nick's to decide.
- Ten tries can't measure a p90: use hundreds.

A rest costs by the attempt, so a faster tool rests more often: a better
tool gives back part of its speed. Costing by the second would end that;
it is a rule, not a number.

## Nick input

**Decision**, asked with `ask-nick` before building: 0211 closed the dead
end with a stand-in (a free crude hatchet and pickaxe, a hammer and a
carving knife for sale). Does it stay, or should the trader sell the
basic hatchet and pickaxe instead? A player with no tool and no coins can
earn nothing, so some free way back must remain. The
early curve is ticket 0009's question; its option A is what the
`headroom` row tries.

## Scope

**In:**
- The numbers above that Nick's answers allow, in `content/tuning/`,
  `content/actions/` and `content/shops.ron`.
- `balance/targets.ron` where an answer moves a target.

**Out (do not do):**
- New actions or items; the rest rule.

## Implementation steps

1. Ask. 2. Change the data. 3. Run the balance example before and after,
   and put both in the PR.

Estimated size: about 80 changed lines.

## Acceptance criteria

- [ ] No persona's report has a `stuck` mark.
- [ ] The woodcutting and mining marks of `balance/targets.ron` are all `ok`.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- The balance report; the content tests.

## Completion notes

*(Filled in by the session that completes the ticket.)*

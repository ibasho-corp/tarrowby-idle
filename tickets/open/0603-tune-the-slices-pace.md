---
id: "0603"
title: "Tune the slice's pace: the first hour"
type: tuning
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["0211"]
nick_input: decision
completed:
---

# 0603 — Tune the slice's pace: the first hour

## Context

What the pacing bots (0602) measured on the public stand-ins, 20 seeds,
7 days, and numbers to try. Each row was measured with 0211 stood in for
by heads that stack, laid over the game's files with `--over`. The rows
were tried together. Nothing here is decided. Rows for stamina, rests and wear by
the attempt are gone with those rules (0212, 0231), and the free tools are
decided (0214).

| Try | From | To | What it moved (p50) |
|---|---|---|---|
| Starting skills (4.93, 4.93, 4.97, 2.98, 2.98 now) | 5, 5, 3, 3, 3 | 5.7, 5.7, 3.7, 3.7, 3.7 | with the four rows below, the casual's first whole point 11m34s → 4m07s |
| `headroom` | 1.0 at 0, 0.5 at 50, 0.25 at 70, 0.06 at 90 | 1.4 at 0, 1.0 at 10, 0.7 at 20, 0.35 at 50, 0.13 at 70, 0.03 at 90 | woodcutting 10 in 17 min, 50 in 12h, 70 in 43h; 89 after a week |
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
- With 75 skills (2026-12-23, 8 tries of 7 days) the casual bot has its first iron
  lump at 21 min, a tool of quality 20 at 3 d 9 h, its first kiln at 5 d 4 h and
  the first load at 6 d. Opening Farming at Foraging 10 and Ranching at
  Carpentry 12 moved none of them (21 min, 3 d 9 h, 6 d 4 h, 5 d 14 h). The bot tries
  all that is new before it upgrades anything, so each page more puts that off; a
  player has the guide, which leads to an upgrade in the first hour.
- The balance example's `--over` doesn't lay a file over one of the private
  checkout's: change `private/files/` in a scratch copy to try a number there.

## Nick input

**Decision**, asked with `ask-nick` before building: the early curve is ticket 0009's question; its option A is what the
`headroom` row tries.

## Scope

**In:**
- The numbers above that Nick's answers allow, in `content/tuning/`,
  `content/actions/` and `content/shops.ron`.
- `balance/targets.ron` where an answer moves a target.

**Out (do not do):**
- New actions or items.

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

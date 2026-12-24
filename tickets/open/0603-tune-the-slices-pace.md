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
- Gear is kept up once 1 quality is lost. That is a tenth of a quality 10 tool,
  so the switch does little for a new gatherer: a share of the quality would
  help weak tools. It is Nick's to decide.
- Ten tries can't measure a p90: use hundreds.
- The balance example's `--over` doesn't lay a file over one of the private
  checkout's: change `private/files/` in a scratch copy to try a number there.

## Done on 2026-12-24: the first hours

The casual bot was at fault, and the guide stopped too early. No number changed.

- **The bot could not look for a vein.** It read "no vein found yet" as "can't be
  done", so it got iron only by luck. It looks for one now, and so does the crafter.
- **The bot played as nobody does**: whatever was new came before anything it had
  begun, over 75 skills. It follows the guide first now (`bots/guide.rs`; the goals
  are the game's own), then goes on with what it knows one job in three, and
  builds a first station of a kind once its level is there.
- **The first hour is measured at the screen** (`played` in `balance/targets.ron`):
  a casual's second visit begins four hours after the first.
- **The guide goes further**: the knife blade becomes a knife; a tool goes to
  quality 20; then a pit kiln with bricks in it. It says so when an upgrade lacks
  a material. Every note is tested to fit its slip.

| Casual, 24 worlds of 7 days (median) | Before | After | Target |
|---|---|---|---|
| First iron lump, at the screen | 21 min | 5 min | 10 min |
| First kill, at the screen | 23 min | 8 min | 25 min |
| First upgrade | 9 h 07 | 22 min | 40 min at the screen |
| A tool of quality 20 | 3 d 9 h | 37 min at the screen (4 h 06) | 60 min at the screen |
| First kiln | 5 d 9 h | 9 h 03 | 1 day |
| First load burnt | 6 d 1 h | 10 h 04 | 1 day |

A person who clicks what the guide lights has the lump at 2 minutes, the knife at 10,
the first upgrade at 12, and the kiln 18 minutes after its chain begins
(`tests/it/opening.rs`). `tests/first_day.rs` holds the bot to the table.

Left here: the early curve (below), the crafter's oven (4 d 12 h, target 2 d) and
second forge (5 d 12 h, target 4 d).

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

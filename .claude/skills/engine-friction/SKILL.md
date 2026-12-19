---
name: engine-friction
description: Use when a ticket's production lines reach 3× its estimate, you work around an engine assumption, boilerplate appears a third time, a budget is missed because of the engine, or to sweep the whole game. Covers judging the fix (AGENTS.md rule 9). Not for making the engine change it decides on (engine-change).
metadata:
  version: "1.0"
---

# Engine friction review

AGENTS.md rule 9: code far bigger than the job is a signal. The engine
and the game are both ours: a missing engine piece is normal work, never
a reason to wait. The numbers only decide *when to look*. What to do is a
judgment, and this skill makes it the same way every time.

`work-ticket` asks for steps 1 and 2 on every ticket. The rest runs only
when they trigger it.

## Steps

### 1. Write the estimate (before the first code)

One sentence and a number: how many production lines the change *should*
take with a good engine, and the reference you compared it with.

- **The reference is another implementation of the same job**: an engine
  example, the same job in another engine or framework (an egui window, a
  Godot scene), or a piece of this repository that does something
  similar. The ticket's expected size is a starting point to check
  against that reference, never the reference itself.
- **A move, rename or refactor counts every call site it touches**, since
  a changed line counts as added.
- **Non-Rust code the change writes (workflows, scripts) is estimated and
  counted by hand on the same line**: "estimate 60 + 15 YAML".
- Count production code only: no tests, snapshots, data files or docs.

Example: "a skill page is one list view and its skin, like the engine's
options screen: 80 lines."

Write it in your working notes before coding; it goes in the PR body
later. Don't revise it after measuring: a wrong estimate is a finding too
(outcome 4).

### 2. Measure

Ticket 0103 brings `cargo xtask code-lines`. Until then, count the added
lines of production Rust against the merge base:

```bash
git diff --numstat "$(git merge-base origin/main HEAD)" -- 'crates/*/src/*.rs' \
  | awk '{a+=$1; r+=$2} END {print "added", a, "removed", r, "net", a-r}'
```

Leave out test modules by eye (a `#[cfg(test)]` block counts as tests).
The measure is **added**; a changed line counts as one removed and one
added. Ratio = measured ÷ estimate.

**The refactor rule:** when net is zero or negative, the ratio triggers
nothing: the change made the game smaller. Signals (step 3) still apply.

| Ratio | What to do |
| ----- | ---------- |
| net ≤ 0 | nothing on the ratio; signals still apply |
| under 2× | nothing; the PR line says "under 2×" |
| 2× to 3× | one line in the Completion notes ("friction: 2.4×, accepted because …") and a log row (step 7) |
| 3× or more | this review, steps 3–7, before opening the PR |
| 10× or more | this review, and fix first unless the review says why not |

### 3. Check the signals

Any of these triggers the review at any ratio:

- **A workaround for an engine assumption**: a `cfg` to dodge engine
  behavior, engine code copied into the game, reaching into an engine
  type's internals, fighting a trait to make it fit.
- **The third copy of the same boilerplate** across screens or skills.
  Search for it: `grep -rn "<a distinctive line you just wrote>" crates/`.
- **A performance budget missed** because of how the engine does
  something (a long offline catch-up, a big bank on the web build).

Answer them in the PR's `Engine friction:` line, at any ratio:
`signals: workaround no · third copy no · budget no`. Each "yes" names the
review's outcome. No trigger: stop here.

### 4. Find where the extra code went

1. Name the job in one sentence, as a player or a reader of the code
   would ("show a skill's actions with their timers").
2. Sort the diff's lines into two piles: **the game's real logic** (rules,
   content, what this game says and decides) and **glue** (lines that
   exist only to get around the engine: setup it could default, state it
   should keep, copies, conversions, workarounds).
3. Each cluster of glue is one **finding**. Most reviews have one to three.

### 5. Pick one outcome per finding, then the leak test

1. **Engine feature**: a generic capability is missing (*would a
   platformer or a farming game want this unchanged?* → engine).
2. **Engine ergonomics or optimization**: the capability exists but costs
   too much code or time to use.
3. **Game-side structure**: the game needs its own data structure, helper
   or reorganization. This is the answer whenever the fix would name a
   game concept.
4. **Accept**: the job really is that big. Say why, and what you'll
   estimate differently next time.

Look the piece up with `cargo shuyi docs <the job or a name>` before
deciding between 1 and 2. **Leak test** for outcomes 1 and 2: the engine
change must not name a skill, item, material, creature, recipe or any id
from the game's data; if only a game-shaped fix helps, it is outcome 3.

### 6. Fix first, or ship and follow up

Never wait. For each outcome 1–3 finding, exactly one of:

- **Fix first**: the fix is one PR's worth or less and cuts the game
  change sharply. An engine change needs Nick's OK and follows the
  [`engine-change`](../engine-change/SKILL.md) skill; a small game-side
  structure (outcome 3) goes in this PR.
- **Ship and follow up**: the game ticket lands with the workaround, each
  marked `// engine-friction: <ticket id>`, and you write two tickets
  (`write-ticket`): the engine or game-structure ticket (its generic
  shape, the leak test passed, the friction numbers in its Context), and
  a game ticket that deletes the workaround, `blocked_by` the first.

At 10× or more, fix first is the default; the review must say why not.

### 7. Log it

Ticket 0103 creates the log, `docs/engine/friction.md`, with this table.
Until it exists, put the row in the ticket's Completion notes:

| Date | Ticket | The job | Area | Estimate | Measured | Net | Ratio | Outcome | Follow-up |
| ---- | ------ | ------- | ---- | -------- | -------- | --- | ----- | ------- | --------- |
| 2026-12-20 | NNNN | one sentence | `screen` | 80 | 260 | +240 | 3.3× | 3: game-side list builder, fixed first | — |

Then put the line in the PR body: "Engine friction: estimate N, measured
M (R×), <outcome>; signals: workaround no · third copy no · budget no".

## Sweep

Tickets only find friction in the code they touch. A **sweep** measures
the whole game once: when a milestone in `docs/ROADMAP.md` closes, or when
the log has three counting rows (accept, or 2×–3× with a net above zero)
on the same area since the last sweep. The session that sees the trigger
writes the sweep ticket (`write-ticket`, block `01xx`): measure the 15
largest screens, skins and flows; for each, the job in one sentence, an
estimate with a reference, and the signals; then steps 4–6 for each
finding, and one ticket per fix.

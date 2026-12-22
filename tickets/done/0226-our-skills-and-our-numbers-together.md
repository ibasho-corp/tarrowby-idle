---
id: "0226"
title: Our skills and our numbers together
type: chore
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0222", "0223", "0224"]
nick_input: none
completed: 2026-12-22
---

# 0226 — Our skills and our numbers together

## Context

Tickets 0222 (the skill list) and 0223 with 0224 (the numbers, the coins,
Rested) were built side by side from the same commit. This joins them, here and
in the private repository.

## Nick input

None.

## Scope

**In:** the merge, what it hid, and new numbers for three open tickets.

**Out (do not do):** tuning (0603); improving and repairing (0220).

## Acceptance criteria

- [x] Content, tests and documents have both: the 85 skills with their ids, and
      the new weights, coins, characteristics and Rested.
- [x] No two tickets share a number.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `a_bed_turns_the_time_past_the_cap_into_rested`: the worst bed too.

## Completion notes

- Git showed conflicts in `items/tools.ron`, the architecture, the naming,
  roster and skills documents and GDD part 01. It didn't show: the cookbook's
  scripts still read and wrote iron coins; three comments still counted in
  iron; the sidebar's groups in `ui.md` still said Wits.
- The three tickets for the new skills were 0223 to 0225. They are 0227
  (Roadbuilding), 0228 (Ghost Hunting) and 0229 (Storytelling). 0221 is kept
  for the pages of upgrading and repairing.
- Bots, 10 tries of 7 days, beside 0224 alone: every target reads the same
  (Woodcutting 50 at 8h59m, 70 at 1d01h; Mining 50 at 10h10m, 70 at 1d02h). The
  casual player's longest wait in the first day is 17m40s (19m00s before), in
  the week 41m20s (38m39s); one player in ten waits 3h56m (48m53s).

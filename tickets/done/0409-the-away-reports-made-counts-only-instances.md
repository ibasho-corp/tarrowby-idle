---
id: "0409"
title: The away report says 0 made for a run that gathered
type: bug
milestone: M1 Vertical slice
model: sonnet-5 / gpt-6.1-terra
effort: low
status: done
blocked_by: ["0405"]
nick_input: none
completed: 2026-12-21
---

# 0409 — The away report says 0 made for a run that gathered

## Context

An hour away felling birch reports "433 attempts · 0 made" above
"Items in: Birch log 312". `AwayReport::made` (`crates/rules/src/away.rs`)
counts `Event::Made`, instances alone (tools and gear), and the
`away.attempts` line (`crates/game/files/en.ron`) shows it as what the
attempts gave. Seen in ticket 0503's gallery.

## Nick input

None.

## Scope

**In:**
- The line counts what the attempts gave: stacks' units and instances, or
  leaves the count out when the lists under it say it.

**Out (do not do):**
- The report's lists, and its layout.

## Implementation steps

1. Sum the report's items got into the line (`shell/modal.rs`'s
   `away_view`), or word it as successes.
2. A unit test on a gathering run and on a crafting run.

Estimated size: about 60 changed lines.

## Acceptance criteria

- [x] A gathering run never says 0 made when items came in.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: `shell::modal::tests`, a gathering and a crafting report.

## Completion notes

Done with 0509, which rebuilt the report: the line sums the units got and
the instances made. The unit test is
`the_away_view_says_what_the_report_holds`. GDD: no system change.

Nothing for the playtest: a count that was wrong is right.

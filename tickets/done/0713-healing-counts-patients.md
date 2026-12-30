---
id: "0713"
title: "Healing's list counts patients"
type: polish
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: done
completed: 2026-12-25
---

# 0713 — Healing's list counts patients

## Context

Healing's list called the people healed recipes: "18 of 18 recipes". Ticket 0704 left it, for the word needed Nick's OK.

## Nick input

Nick, 2026-12-25, asked whether "patients" is right: he thinks so.

## Scope

**In:**
- "18 of 18 patients", "Search patients" and "No patients match" on Alchemy's Healing tab.

**Out (do not do):**
- The word anywhere else: the test that bans it exempts these three texts alone.

## Implementation steps

1. The three texts and where they are chosen. 2. The ban's exemption.

Estimated size: about 60 changed lines.

## Acceptance criteria

- [x] The three texts on the Healing tab, and recipes on the others.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- The tab's count, search and empty state; the ban still holds for every other text.

## Completion notes

None.

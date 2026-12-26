---
id: "0694"
title: "Every made good has a use, or is on the list of those only sold"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["0691", "0693"]
nick_input: none
completed:
---

# 0694 — Every made good has a use, or is on the list of those only sold

## Context

Pottery's goods had no use and no check said so. After 0690 to 0693 a test over the whole content keeps it from coming
back, and the documents catch up.

## Nick input

None.

## Scope

**In:**
- `every_good_has_a_use`: each item some work makes is used by the rules, or is on a named list in the test, which fails
  too when an item on it has got a use.
- The `worth` example counts what breaks.
- The design documents and the GDD: quality, food and cooking, smithing, stations, economy, roster.

**Out (do not do):**
- Uses for the goods on the list: each a ticket of its own.

## Implementation steps

1. The test, seen failing on the content before 0691.
2. `worth`, then the documents.

Estimated size: about 400 (100 of them private) changed lines (code, tests, docs, this file).

## Acceptance criteria

- [ ] The list names every good that is only sold, and nothing else.
- [ ] `worth` stays within its band for the four skills that use wares.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or is left to 0694, which says so.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- `every_good_has_a_use`, over the whole content.

## Completion notes

*(Filled in by the session that completes the ticket.)*

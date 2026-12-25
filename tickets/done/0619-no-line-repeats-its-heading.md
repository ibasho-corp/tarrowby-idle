---
id: "0619"
title: No line repeats its heading
type: fix
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0619 — No line repeats its heading

## Context

"Any one of these opens it" stood under a line that says so already.

## Nick input

`None.` His notes on demo 17 say what he wants.

## Scope

**In:**
- All texts read; lines that repeat their heading cut.
- The rule in `docs/design/naming.md` section 5, and a test.

**Out (do not do):**
- New texts.

## Acceptance criteria

- [x] No description says only what its name says.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/links.rs`: `no_text_says_what_its_heading_says`.

## Completion notes

- 77 item descriptions had such a sentence; 37 of them were nothing else and are empty now.
- Of the screens: the locked page, a new field and bed, the den, bank slots, the shed, leaving unsaved, another window.

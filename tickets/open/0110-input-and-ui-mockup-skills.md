---
id: "0110"
title: Game skills for input and for UI mockups shown to Nick
type: infra
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: blocked
blocked_by: ["0010"]
nick_input: answer-first
completed:
---

# 0110 — Game skills for input and for UI mockups shown to Nick

## Context

Visions of Shuyi has a `keyboard-input` skill (its actions, keymap, Nick's default
keys) on top of the engine's `shuyi-input`, and an `ascii-art` skill for
mockups. This game's shell will take heavy inspiration from Melvor Idle
(AGENTS.md rule 15), which is mouse-first, so how input works is a design
decision, and `ask-nick` needs a way to show Nick layouts before they are
built.

**Blocked:** until the first `00xx` UI decisions (mouse vs keyboard, the
shell's layout) are answered; whoever files them adds their ids to
`blocked_by` and sets `status: todo`. Mouse vs keyboard is answered:
ticket 0010, mouse only (no shortcuts, no key paths;
[ADR-0011](../../docs/adr/0011-mouse-only-no-keyboard-shortcuts.md)),
so the `input` skill is a mouse skill. The shell's layout is still
Nick's to answer (no ticket filed yet).

## Nick input

**Answer first:** the `00xx` tickets above.

## Scope

**In:**
- An `input` skill for this game: its actions, where the keymap is, the
  mouse and touch rules the decisions set, on top of `shuyi-input`.
- A `mockup` skill: making a picture of a proposed screen (`cargo shuyi
  frame-png` of a throwaway view, or another way the engine offers),
  stored in the private repository, shown through `ask-nick`; the rule-15
  check (not a copy of Melvor's look).
- The loaders regenerated; `ask-nick` points at `mockup`.

**Out (do not do):**
- Building screens.

## Implementation steps

1. Read the decisions; write both skills; run `cargo shuyi check-skills`.

Estimated size: about 400 changed lines.

## Acceptance criteria

- [ ] Both skills pass `cargo shuyi check-skills .claude/skills`.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (this one changes none).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- None (skills).

## Completion notes

*(Filled in by the session that completes the ticket: what was done, deviations,
follow-up tickets created, notes for Nick.)*

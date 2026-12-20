---
id: "0405"
title: Toasts, floaters, modals and the away card
type: feature
milestone: M1 Vertical slice
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: ["0403"]
nick_input: none
completed:
---

# 0405 — Toasts, floaters, modals and the away card

## Context

Gains and loot show as merged toasts and rising floaters; confirmations,
quantities, the catch-up bar and the away report are modals drawn inside
the shell so time keeps running (engine 2367, a modal over a running
simulation, is parked)
([`docs/architecture.md`](../../docs/architecture.md) §13.6, §13.8, §15;
[`docs/design/actions-and-time.md`](../../docs/design/actions-and-time.md)).
The away card has our own title ("While you were away"), not Melvor's.

**Mouse only** (Nick, 2026-12-20, ticket 0010;
[ADR-0011](../../docs/adr/0011-mouse-only-no-keyboard-shortcuts.md)):
no keyboard shortcut, focus, key path or help row naming keys; every
control is a click, and Harness tests click. Where this ticket's text
below still says keys, ADR-0011 wins; ticket 0408 removes whatever a
merged ticket added for the keyboard.

## Nick input

None.

## Scope

**In** (build plan T13): `shell/{toasts,modal}.rs`: merge-by-key toasts,
floating gains, Confirm, Quantity, CatchingUp bar, Away report card,
StorageFull; log strip; `play.ron`: `cheat_away_1h` shows the report.

**Out (do not do):**
- ItemMenu's contents (0406 fills it for the bank), tooltips (T43),
  spark banners (T40).

Files touched: `crates/game/src/{shell/toasts.rs,shell/modal.rs,skin/glyph/{toasts,modal}.rs}`,
`play.ron`.

## Implementation steps

1. `shell/toasts.rs`: toasts merged by key within 60 frames ("+7 birch
   log QL 31.2"), life 180 frames (600 for rare finds and broken tools),
   at most 5, each kind can be turned off; floaters ("+0.022230") over
   the active card; ages count ticks; the log strip.
2. `shell/modal.rs`: `ModalView` (`CatchingUp { done, total }`,
   `Away(AwayView)`, `Confirm`, `Quantity`, `ItemMenu` shell,
   `StorageFull`) and their input; a modal takes input first; a click
   outside closes it.
3. Away card from `AwayReport`: time away and simulated, what ran and
   when/why it stopped, per-skill before → after with decimals and whole
   points crossed, items in/out with average QL, kills, deaths, Rested
   earned; Continue. Shown for gaps ≥ 5 min; shorter ones are a toast.
4. Painters recording `MODAL`, `TOAST` hits.
5. `play.ron`: `cheat_away_1h`, the catch-up bar, then the report.

Estimated size: about 1,100 changed lines.

## Acceptance criteria

- [ ] Repeated gains merge into one toast; at most 5 show.
- [ ] A 1 h away shows the catch-up bar, then a report whose numbers equal the `AwayReport`.
- [ ] Sidebar and header stay live under a modal; a click outside or on its close mark closes it (no key does).
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: toast merging and ageing; away view from a fixture report.
- Harness: a click outside a modal closes it.
- `play.ron`: `cheat_away_1h` shows the report.

## Completion notes

*(Filled in by the session that completes the ticket.)*

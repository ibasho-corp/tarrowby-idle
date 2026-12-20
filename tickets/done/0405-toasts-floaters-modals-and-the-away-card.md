---
id: "0405"
title: Toasts, floaters, modals and the away card
type: feature
milestone: M1 Vertical slice
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: done
blocked_by: ["0403"]
nick_input: none
completed: 2026-12-19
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

- [x] Repeated gains merge into one toast; at most 5 show.
- [x] A 1 h away shows the catch-up bar, then a report whose numbers equal the `AwayReport`.
- [x] Sidebar and header stay live under a modal; a click outside closes it.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: toast merging and ageing; away view from a fixture report.
- Harness: a click outside a modal closes it.
- `play.ron`: `cheat_away_1h` shows the report.

## Completion notes

**What was done.**

- `view/overlay.rs` (new, re-exported from `view/mod.rs`, replacing
  0403's empty stubs): `ToastKind` (`Got`, `Level`, `Coins`, `Broke`,
  `Rare`, `Stopped`, `Refused`, `Away`), `ToastView`, `FloaterView`,
  `ModalView` (title, close mark, buttons, `ModalBody`), `CatchingUpView`,
  `AwayView` (`away_steps`, `simulated_steps`, `rested_steps`, summary
  lines, sections of `AwayRow`s with their raw numbers, scroll),
  `ConfirmView`, `QuantityView`, `LogView`. `ShellView` gains `floaters`.
- `shell/toasts.rs`: `Toasts` (shown, floaters, log, kinds off) in
  `UiState`. A part merges into a toast of the same thing (one item's
  gets with their QL sum, one skill's levels, coins) younger than 60
  ticks; life 180 ticks, 600 for a rare find and a broken tool; at most 5,
  the oldest leaving first; `set_on(kind, false)` hides a kind but the log
  keeps it. Floaters `+0.022230` for each `Gained`, 60 ticks. The log
  keeps the last 100 parts (merged into its newest line when the same) for
  the log page (`log_view`, routed in `intent::page_view`). Events, stop
  reasons and refusals in words from `en.ron` (`toast.*`, `stop.*`,
  `refused.*`).
- `shell/modal.rs`: `shown` (the catch-up bar while `world.away` is open,
  whatever else is open; else `UiState.modal`), `build` for every
  `ModalOpen` (now `StorageFull`, `Away(report)`, `Confirm`, `Quantity`,
  `ItemMenu(holding)`), `away_view` from an `AwayReport` (time away and
  simulated, past the cap, Rested earned, what ran, when and why it
  stopped, attempts and made, deaths, coins, rare finds; then skills and
  characteristics before → after with six decimals and the whole points
  crossed, items in with average QL, items out, food eaten, kills, tools
  broken), `after_away` (report for 5 min or more, else an `Away` toast),
  `pointer` (a modal takes the pointer first: buttons by index, the close
  mark or any click outside it closes all but the catch-up bar; the wheel
  scrolls the report). Quantity: −10, −1, +1, +10, the most, OK, Close,
  for a `QuantityFor` (`Start(action)` with `Until::Count`).
- `shell/mod.rs`: each frame ages the toasts by its ticks, shows the
  frame's events (and the bank-full notice when the work stops on a full
  bank), opens the report or adds the toast when an away run closes; a
  refused command is a toast (and the notice for a full bank). Under a
  modal the page gets no pointer and the keys reach only Cancel (closes a
  closable modal, else the pause menu as before).
- Painters: `skin/glyph/modal.rs` (the page dimmed, a `MODAL` hit over it
  as `hit::OUTSIDE`, a double-edged box sized to its body with `hit::BOX`,
  title on the top edge, the close mark `hit::CLOSE`, the body, buttons
  along the foot each a `MODAL` hit of its index); `skin/glyph/toasts.rs`
  (toasts stacked from the foot of their corner, ink by kind, dim in their
  last 30 ticks, each a `TOAST` hit; floaters rising four rows; the log
  page). Toasts are painted after the modal, so they stay live over it.
- Tests: unit (merging and ageing, at most five, kinds off, events into
  words; away view from a fixture report, the 5-minute threshold,
  quantity steps, clicks inside and outside a modal, wrapping); Harness
  (`tests/it/modal.rs`: the hour away shows the bar, then a report whose
  numbers equal `Session::last_report`; time, sidebar and header go on
  under it; a click outside closes it, inside its box doesn't; Continue;
  work shows toasts and floaters, a click dismisses a toast, the log
  page lists lines). `play.ron`: `cheat_away_1h` shows the catch-up bar,
  then the report. The fresh view's golden gains `floaters: []`.

**Deviations.**

- `ModalView` is a struct (title, close mark, buttons, `ModalBody`)
  instead of architecture §13.6's enum, so the painter and the pointer
  read the frame's parts once and a skin needs no text of its own; the
  `StorageFull` body carries its lines. Architecture §13.6 and §13.8 say
  so.
- Skill gains are floaters only (no toast kind), and floaters rise over
  the page's corner above the toasts: the active card's position is the
  cards' painter's (0404), which can anchor them.
- A click outside a modal on the sidebar closes the modal and still opens
  the page (both "stay live"); a click on a toast dismisses the toast and
  leaves the modal open.
- The item menu is the frame only (its title and Close); 0406 fills its
  rows. Quantity's `QuantityFor` has `Start` only until 0406 adds the
  bank's.
- Mouse only (ADR-0011, ticket 0010): every modal control is a hit; no
  key was added (Cancel's existing close is kept for 0408 to remove).
- GDD: no system changes (toasts and modals are the shell's look of
  existing systems); the private checkout at this pin has no
  `docs/gdd/` to update.
- Size: about 1,600 production lines and 600 of tests against the
  estimate of 1,100 (under 3×).

**Engine gaps** (`engine-notes.md`, rev `aec2415`):

- A modal over a running simulation (engine 2367, parked): every modal is
  painted inside the shell.
- Toasts, floating text and a message log (engine 4102, 3277, 2766): the
  game's own queue, floaters and log in `shell/toasts.rs`.
- `play.ron` can't pass time without frames (3469, noted by 0403): the
  `cheat_away_1h` channel stands in.

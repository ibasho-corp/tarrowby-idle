---
id: "0404"
title: "Skill pages: Cards and Workbench"
type: feature
milestone: M1 Vertical slice
model: sonnet-5 / gpt-6.1-terra
effort: high
status: done
blocked_by: ["0403"]
nick_input: none
completed: 2026-12-19
---

# 0404 — Skill pages: Cards and Workbench

## Context

Gathering pages show a grid of action cards; crafting pages show a
recipe list with a detail pane that leads with the quality story. Every
number on them comes from `Sim::plan`, so a card never promises a chance
the rules don't roll ([`docs/architecture.md`](../../docs/architecture.md)
§9.1, §13.6, §13.9; [`docs/design/ui.md`](../../docs/design/ui.md)). Our
look, not Melvor's: no `N / 99` pill, no rounded cards, no
Requires/Produces/Grants triptych (§13.6).

## Nick input

None.

## Scope

**In** (build plan T12): `pages/{cards,workbench}.rs` (views from
`Sim::plan`: chance, pips, time, QL range, takes, tool, familiarity,
progress; Workbench detail leads with the QL story) and their painters;
start/stop by click and keys; view goldens; Harness card click;
`play.ron`: start the first card, a log arrives.

**Out (do not do):**
- Improve and Repair tabs (T19), tooltips (T43), toasts (0405).

Files touched: `crates/game/src/{pages/{cards,workbench}.rs,skin/glyph/{cards,workbench}.rs}`,
`crates/game/tests/views/**`.

## Implementation steps

1. `pages/cards.rs`: `CardsView` of `CardView`s (§13.6) per tab:
   `build(&Sim, &UiState, &Text)` from `Sim::plan` (chance in tenths of a
   percent, stars as pips, seconds, QL range, takes as `StackChip`s,
   `ToolChip`, familiarity, progress of the active attempt, locked
   reason); `input` → `Intent::Run(Start/Stop)`, `Tab`, focus. Four
   32×7-cell cards per row.
2. `pages/workbench.rs`: `WorkbenchView` (tabs, recipe rows, scroll,
   `RecipeDetail`: tool QL and damage, inputs and the QL they will use,
   output QL range, chance, gain/h, items/h, Start/Stop under a bar).
3. Painters `skin/glyph/{cards,workbench}.rs` recording `CARD`, `RECIPE`,
   `TAB`, `BUTTON` hits.
4. Routing lines in `shell/intent.rs` for `Cards` and `Workbench`
   layouts; UI text keys in `en.ron` (one section).
5. View goldens under `tests/views/` (`UPDATE_VIEWS=1`).
6. `play.ron`: open Woodcutting, `Confirm` on the first card, `wait`,
   the bank holds a log (`/scene/data/header/active`).

Estimated size: about 1,600 changed lines.

## Acceptance criteria

- [x] Woodcutting and Mining show cards; Carpentry and Smithing show a workbench with a detail pane.
- [x] A card's chance, time and QL range equal `Sim::plan`'s.
- [x] A click starts and stops an action; the header's active strip follows (mouse only: ADR-0011, see the notes).
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: `build` for a fixture world (locked card, missing tool, active progress).
- View snapshots: one per layout.
- Harness: click a card sends `Start`; keys reach every card.
- `play.ron`: start the first card, a log arrives.

## Completion notes

**What was done.**

- `pages/mod.rs`: what the skill pages share. `tabs` lists each tab's
  actions (the tab the action names, else the first tab of its skill or
  kind; one tab for a page with none), the lowest level needed first,
  then the easiest; empty tabs, hidden actions never done and the
  Improve/Repair/Enchant kinds (T19) are left out. `PlanView` holds one
  attempt's numbers, every one from `Sim::plan`: chance (ppb, tenths of
  a percent, text), pips, steps and time, QL range (raw and text), gain
  and items per hour, takes as `StackChip`s, the tool as a `ToolChip`,
  `FamiliarityView` (level, completions, text). `refusal_text` words
  the first of the plan's `missing` (needs a skill level, a station, a
  tool by name, out of an input, bank full).
- `pages/cards.rs`: `CardsView` (tabs, tab, cards, scroll) of `CardView`s
  (dense id for its intents, not serialized; name, icon, locked reason,
  `PlanView`, the running attempt's progress, active, new = never done);
  `click` (Stop on the running card, Start on an open one, nothing on a
  locked one) and `input` (pointer only: `TAB`, `CARD` clicks, the wheel
  over the grid).
- `pages/workbench.rs`: `WorkbenchView` (tabs, recipe rows with chance or
  reason, scroll, selected, `Box<RecipeDetail>`). The detail leads with
  the QL story (`Expected QL lo-hi`, then what bounds it: what the skill
  allows, the inputs' weighted QL and the tool's term for making, the
  source's cap for gathering), then chance, pips, time, familiarity,
  gain/h and items/h, each input with the QL it will use and how many
  the bank holds (a missing one marked), the tool's QL and damage, the
  station, what it makes, the reason it can't start, and Start/Stop
  under the attempt's bar. `press` and `input` (pointer only: `TAB`,
  `RECIPE`, `BUTTON`, the wheel over the list).
- Painters `skin/glyph/{cards,workbench}.rs`: a shared tab row (`TAB`
  hits), four square cards to a row, seven cells tall (`CARD` hits), the
  running card in the focus ink with its attempt's bar; a 44-column
  recipe list (`RECIPE` hits) and a card-framed detail with its button
  (`BUTTON` hit, item 0). Pips and bars are pixel overlays; QL story in
  its band's ink with the number beside it.
- Routing: `shell/intent.rs` builds the two views and routes the pointer
  to their `input`; `skin/glyph/shell.rs` paints the page body; a tab
  change clears the page's selection and scroll. UI keys `pages.*` and
  `bench.*` in `en.ron`; `TabView` in `view/mod.rs`.
- Tests: unit tests of `tabs`, `build` on the tiny fixture (a card's
  numbers equal its plan; a locked card says why and starts nothing; a
  card without its tool says so; the running card's progress and a click
  that stops it; the second tab; the workbench detail's QL story,
  inputs, makes and button; a recipe short of inputs; a selection past
  the list); Harness tests (gathering pages show cards and crafting pages
  a workbench with hits; each card's numbers equal `Sim::plan`; a click
  on a card starts it and the header's strip follows, a second stops it;
  a tab click on Smithing; a recipe click picks it and its button starts
  and stops it); view goldens `tests/views/cards_woodland.ron` and
  `workbench_woodland_saw.ron` (tiny content), `shell_fresh.ron`
  rewritten; `play.ron` "a click on the first card starts it and an
  attempt completes".

**Deviations.**

- Mouse only (Nick, ticket 0010, ADR-0011): no key path, focus or
  `page_action` routing was added for the cards or the workbench; Harness
  tests click. The shell's existing key paths (0403) are ticket 0408's.
- `play.ron` can't click (engine 3472): a tools-only debug channel,
  `cheat_click_first`, gives the shell the intents of a click on the
  first card (or a workbench's Start), after the frame's own input. The
  scenario checks the active strip, the card's `active`, and `new` turned
  false (an attempt completed); the bank's view is ticket 0406's, so the
  log itself isn't read.
- The card's numbers sit in a shared `PlanView` (also the detail's)
  rather than flat on `CardView`; chance is kept exact in ppb beside the
  tenths of a percent; familiarity is `(Level, done)` rather than
  `(level, done, next)` (the next level's count needs the curve's
  inverse). Architecture §13.6 is brought in line.
- Cards are as wide as four fit (31 columns on the 130-column page), not
  a fixed 32.
- GDD: `private/docs/` holds no GDD yet; this ticket builds screens
  `docs/design/ui.md` already describes and adds no game system.

**Engine gaps.** No pointer step in `play.ron` or `frame-png` (engine
3472): `engine-notes.md` and architecture §15 have the workaround.

### For the next playtest

- The cards' and the detail's density at 1280×720 (pictures go in the
  private repository's `docs/pictures/pr/0404/`).
- Whether the running card should keep its familiarity line (it shows
  the attempt's bar in its place).

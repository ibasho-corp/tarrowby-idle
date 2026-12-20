---
id: "0404"
title: "Skill pages: Cards and Workbench"
type: feature
milestone: M1 Vertical slice
model: sonnet-5 / gpt-6.1-terra
effort: high
status: todo
blocked_by: ["0403"]
nick_input: none
completed:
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

- [ ] Woodcutting and Mining show cards; Carpentry and Smithing show a workbench with a detail pane.
- [ ] A card's chance, time and QL range equal `Sim::plan`'s.
- [ ] Click or `Confirm` starts and stops an action; the header's active strip follows.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: `build` for a fixture world (locked card, missing tool, active progress).
- View snapshots: one per layout.
- Harness: click a card sends `Start`; keys reach every card.
- `play.ron`: start the first card, a log arrives.

## Completion notes

*(Filled in by the session that completes the ticket.)*

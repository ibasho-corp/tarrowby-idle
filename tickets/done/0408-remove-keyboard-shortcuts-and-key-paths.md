---
id: "0408"
title: Remove keyboard shortcuts and key paths from the slice's screens
type: feature
milestone: M1 Vertical slice
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: done
blocked_by: ["0401", "0403", "0404", "0405", "0406", "0407"]
blocks: ["0601"]
nick_input: none
completed: 2026-12-21
---

# 0408 — Remove keyboard shortcuts and key paths from the slice's screens

## Context

Nick decided on 2026-12-20 that the game is played with the mouse alone
(ticket 0010, [`docs/design/ui.md`](../../docs/design/ui.md) §5,
[ADR-0011](../../docs/adr/0011-mouse-only-no-keyboard-shortcuts.md)).
The M1 screen tickets were written for "mouse first with a key path for
everything" (ADR-0009 decision 2, now superseded): 0401 (a long-form
`ActionSet` and its keymap), 0402 (the title, before 0403), 0403 (focus
regions, a help row naming keys, top-level `Cancel` → pause, "keys reach
every row"), 0404–0407 (key paths on cards, recipes, slots, sheets).
Some of them were already in progress when the decision came, so this
ticket takes out whatever the merged ones added for the keyboard and puts
an on-screen control where a key was.

The engine's own screens and widgets keep reacting to the six
`UiAction`s; that stays (ADR-0011 §5). The game adds none of its own.

## Nick input

None. Verified by Harness tests and `cargo shuyi frame-png` pictures
(private repository); what is left to judge by playing goes in the
Completion notes under `### For the next playtest`.

## Scope

**In:**
- `crates/game/src/actions.rs` and `stages.rs`: `Action` is
  `Ui(UiAction)` only; every game action (`NextRegion`, `PrevRegion`,
  `NextTab`, `PrevTab`, `Toggle`, `ItemMenu`, `Bulk`, `Search`, `Go*`)
  and any binding to a mouse button removed; `crates/game/files/keymap.ron`
  names only the six `UiAction`s (their defaults, layouts and pad table
  as the template has them).
- The shell: `Shell::actions()` gives `Some(vec![])`; top-level `Cancel`
  no longer opens the pause menu; a **Menu** button in the header (a
  `HEADER` hit) autosaves, then pushes the engine's `PauseMenu`.
- Keyboard focus out: `shell/focus.rs`, `Focus`, `FocusView`, focus in
  `UiState` and in each page's `input` removed; hover highlights take
  their place where a focus highlight was drawn.
- The help row naming keys becomes the hint row (what a click does on
  the hit under the pointer, in words) or is left empty; no `{Action}`
  span in any of the game's text (`crates/game/files/en.ron`, page text
  keys); the engine's help lines that live in the game's `en.ron`
  (`title.help`, `pause.help`, `over.help`, `options.help.*`) reworded
  with no key or emptied.
- The title: Quit is a clickable row where `ctx.platform.can_quit()`
  (it was `Cancel`, named in `title.help`).
- Every modal has a close mark and closes on a click outside; no modal
  waits for a key.
- A scroll bar (arrows and a track, `SCROLL` hits, architecture §13.6)
  beside every list or grid that scrolls: the sidebar, the recipe list,
  the bank grid, the log strip. The wheel keeps working.
- Tests: key-path Harness tests (`harness_keys.rs`, "keys reach every
  row/card", "every hit has a key path") deleted or rewritten as clicks
  (`Harness::click`, `click_text`, `wheel`); `play.ron` scenarios that
  press keys in the shell rewritten to reach the same state through a
  tools-only debug channel (`ctx.debug_view.on()`, explicit ids, as the
  existing `cheat_*`), until engine 3472 gives the script click steps.
- Typing in the bank's search box must not fire the `UiAction`s whose
  defaults are letters, Space or Backspace (`keymap.ron`: `w a s d z x`,
  Space, Backspace). Test it; if the engine fires them, write an
  `engine-notes.md` entry (AGENTS.md *When the engine is wrong*) and
  tell Nick.
- Only what the merged tickets actually added: a ticket that already
  built mouse only needs nothing here.

**Out (do not do):**
- Opening the engine's Options or Key bindings screens from the shell or
  the title: they can be left only by Cancel today (ADR-0011
  *Consequences*); the proposed engine requests are in
  [`docs/ROADMAP.md`](../../docs/ROADMAP.md).
- Taking up engine 2429 (no controller, optional actions) when it lands:
  its own small ticket then.
- Removing the six `UiAction`s or their default keys.
- Tooltips and breakdowns (T43).

## Implementation steps

1. `grep -rn "NextRegion\|PrevRegion\|NextTab\|PrevTab\|Toggle\|ItemMenu\|Bulk\|Search\|GoBank\|GoShop\|GoCharacter\|GoCombat\|GoLog\|Focus\|MouseRight\|UiAction::Cancel\|UiAction::Confirm" crates/game play.ron`
   and `grep -n "{[A-Z][A-Za-z]*}" crates/game/files/en.ron` for the list
   of what to remove.
2. `actions.rs`, `keymap.ron`, `stages.rs`: shrink `Action`.
3. `shell/mod.rs`, `shell/state.rs`, `shell/intent.rs`: drop focus and
   key routing; add the Menu button's view (`HeaderView`), painter hit
   and intent (`Intent::Pause`: autosave, `Push(PauseMenu)`).
4. Each page's `input` (`pages/*.rs`): read `input.pointer()` only.
5. Modals' close mark; scroll bars on the lists and grids
   (`skin/glyph/*.rs` record `SCROLL` hits; `UiState` scrolls move by
   a click on an arrow or the track).
6. Text: the hint row, `en.ron`'s help lines, the title's Quit row.
7. Tests and `play.ron` as in *Scope*.

Estimated size: about 700 changed lines (code mostly removed, the Menu
button, close marks and scroll bars added, tests rewritten, this file).

## Acceptance criteria

- [x] `grep -rn "NextRegion\|PrevRegion\|NextTab\|PrevTab\|Toggle\|ItemMenu\|Bulk\|GoBank\|Focus\b\|FocusView\|MouseRight" crates/game` finds nothing.
- [x] `keymap.ron` binds only Up, Down, Left, Right, Confirm and Cancel.
- [x] No `{Action}` span in the game's own text; the engine help lines in `en.ron` name no key.
- [x] Harness: a click on the header's Menu button autosaves and opens `pause`; a click on Resume returns to the shell.
- [x] Harness: pressing Cancel or Confirm in the shell does nothing (no transition, no intent).
- [x] Harness: each modal closes on a click outside and on its close mark.
- [x] Harness: the wheel and the scroll bar each scroll the bank grid and the sidebar.
- [x] Harness: typing into the bank's search box filters it and moves, confirms or cancels nothing (or an `engine-notes.md` entry says why it can't yet).
- [x] The title offers Quit as a clickable row where the platform can quit.
- [x] No test walks a screen by keys; `play.ron` presses no key in the shell.
- [x] `cargo shuyi lint` (SH2101) and `cargo shuyi check-keys` pass.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (this one changes none).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Harness: the Menu button; Cancel and Confirm ignored by the shell;
  modal close by click; scroll by wheel and by the scroll bar; typing in
  the search box.
- View snapshots: `ShellView` goldens updated (no `help` spans, no
  `focus`; the Menu button and the hint).
- `play.ron`: the existing scenarios still pass without key presses in
  the shell.

## Completion notes

**What was done.**

- `actions.rs` and `files/keymap.ron`: the engine's six moves and nothing
  else. `Shell::actions()` is empty; `shell/focus.rs`, `Focus`,
  `FocusView`, the help spans and every key path are gone, and so is
  `session/screen.rs`, a key-driven screen no module named any more.
- `shell/pause.rs`: the header's **Menu** button saves and opens the game's
  own menu (ADR-0012): Resume, Settings, Save now, Back to the title, Quit
  where the platform can; a close mark, a click outside, and a line on how
  the save went. Still named `pause`.
- `view/scroll.rs`, `shell/scroll.rs`, `skin/glyph/scroll.rs`: one scroll
  bar (arrows, a track, a thumb to drag, `SCROLL` = 12) for the sidebar,
  the cards, the recipes, the bank's grid, the shop's offers, the combat
  areas, the log and the away report, shown only when the rows overflow.
  The shell alone scrolls, with the pointer anywhere over the list, and
  never past its end.
- `skin/glyph/hover.rs` and `shell/hint.rs`: what the pointer is over is
  lit, and the hint row says in words what a click there does.
- Close marks on the bank's item menu and the shop's picker, as the modals
  have; a click outside closes them even over nothing. One button look
  (`skin/glyph/shell.rs`, `button`) in place of brackets.
- The title: New game's question has two answers to click, in the menu's
  place while it is asked; Cancel no longer quits.
- Settings: fullscreen and three volumes (the engine's own settings).
- `click_` debug channels (`shell/cheats.rs`) replace `cheat_click_first`:
  `click_sidebar_bank__right_slot_0` plays its clicks one a frame through
  the pointer's own path. `play.ron` and `frame-png --debug` use them.
- A world opened from the title shows on its first frame: `session::open`
  builds the view, which used to be empty for one frame.

**Deviations.**

- The menu is the game's, not the engine's `PauseMenu`: ADR-0012.
- The title's Options row is gone: the engine's Options screen is left only
  by a key (this ticket's *Out*). Its rows moved to Settings, which was not
  in the scope but would otherwise have left no volume or fullscreen.
- Shift-click is gone with `Bulk`: the engine's pointer sees a held Shift
  only as a bound action (`engine-notes.md`). `docs/design/ui.md` §5 still
  names it.
- The unused `ModalOpen::ItemMenu` stub is removed; the bank draws its own.
- Frames of what runs are `FrameKind::Active` and the lit ink `Ink::Lit`;
  the files still call them `focus`, which the merged art uses.
- Typing in the search box fires no action: the shell declares none, so no
  engine note was needed.
- Size: about 4,700 changed lines, 2,100 of them removals, against an
  estimate of 700. The scroll bar (which the engine lacks), the menu, the
  settings rows and the click channels are the additions.

**Follow-up tickets:** none.

GDD: no system change

### For the next playtest

- Selling a whole stack takes two clicks (pick it or right-click it, then
  Sell all), with no shift-click: is that enough?
- The world holds still under the menu and the time is credited after;
  under the other boxes it runs on.
- Volumes move by tenths, with no bar to drag.

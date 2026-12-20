---
id: "0403"
title: The shell frame
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0205", "0402"]
nick_input: none
completed: 2026-12-19
---

# 0403 — The shell frame

## Context

While a world is loaded the only screen is `Shell`: it owns the
`Session`, draws a sidebar of skill pages, a header with the active
action strip, the page and a help row, and keeps every modal inside it
so the simulation never stops
([ADR-0008](../../docs/adr/0008-one-root-shell-views-as-data-graphics-as-a-skin.md);
[`docs/architecture.md`](../../docs/architecture.md) §13.4–§13.7;
[`docs/design/ui.md`](../../docs/design/ui.md)). Melvor Idle is a UX
reference only (AGENTS.md rule 15): a sidebar of skills, never its
layout, names or look.

## Nick input

None.

## Scope

**In** (build plan T11): `Shell` screen (update/draw/actions/state_hash),
`UiState`, `Intent`, `Focus`, `view/{mod,header,sidebar}.rs` (groups and
pages from content, fractional bars, active strip, characteristics
footer), their glyph painters, `stages::start` and `with_scene`, cheat
channels, top-level `Cancel` → autosave + engine `PauseMenu`; Harness
tests (click a sidebar row; keys reach every row); `play.ron`: title →
New → `shell`.

**Out (do not do):**
- Page bodies (0404–0407), toasts and modals (0405), tooltips (T43).

Files touched: `crates/game/src/{shell/{mod,state,intent,focus}.rs,view/**,skin/glyph/{shell,header,sidebar}.rs,stages.rs}`,
`play.ron`.

Until this lands, ticket 0402's stand-in `session::screen::SessionScreen`
(screen name `session`) holds the world: `Shell` replaces it where
`session::open` returns it, where `session::system::on_system` and
`session::ring::crash_record` reach it (`game.screen_mut`/`screen`),
and in the Harness tests that name it (`tests/it/main.rs`); the
stand-in's file is deleted. Write a save with
`saves::write(&mut ctx.storage, &session.prepare_save(clock::now_ms()))`
whenever `FrameOut::save_now` says, and before pushing an engine
screen.

## Implementation steps

1. `shell/mod.rs`: `Shell: Screen<Data>` with `update` in the order of
   §13.4 (reload check, `session.frame(ticks, clock::now_ms())`, events →
   toasts/log, build view, input → intents, intents → commands / page
   change / modal / autosave then `Push(PauseMenu)`), `draw` via the
   skin, `state_hash` = the world's hash.
2. `shell/state.rs`: `UiState` (page, tab per page, focus, scrolls,
   selection, modal, toasts, floaters, log).
3. `shell/intent.rs`: `Intent` of §13.6 and the page routing table
   (append-only shared file, one line per page ticket).
4. `shell/focus.rs`: `Focus` regions (`Sidebar`, `Tabs`, `Body`,
   `Detail`, `Modal`) and key navigation; hover moves focus only on
   frames the pointer moved.
5. `view/mod.rs`: `ShellView`, `PageView` (every variant declared,
   empty bodies), `IconRef`, `Level`, chips, `ButtonView`, `FocusView`;
   `Serialize + JsonSchema + PartialEq`.
6. `view/sidebar.rs`: groups as folding headers, a page row once a hosted
   skill has an unlocked action, lead skill's whole number + 1 px
   fractional bar, fixed rows (Bank, Shop, Character, Log, Settings),
   Brawn/Wits/Spirit footer; `ListCursor` window + wheel.
   `view/header.rs`: page title, skill with 6 decimals, coins, bank
   slots; the active strip (action, bar, time left, spark marker,
   stamina, hunger, Rested).
7. Painters `skin/glyph/{shell,header,sidebar}.rs` recording hits
   (`SIDEBAR`, `HEADER`).
8. `stages.rs`: `start()` → `Shell`; `tools()` adds `.with_scene::<Shell,
   ShellView>("idle shell", ...)`; cheat channels `cheat_away_1h`,
   `cheat_kit_slice`, `cheat_skill_50` through `ctx.debug_view.on()`
   (explicit ids only).
9. `play.ron`: title opens; New game opens `shell` (one scenario block).

Estimated size: about 1,400 changed lines.

## Acceptance criteria

- [x] New game opens the shell; the sidebar lists the slice pages from content; the header shows coins and bank slots.
- [x] Clicking a sidebar row opens its page; every row is reachable by keys.
- [x] `Cancel` at top level autosaves and opens the engine's pause menu; time away in it is credited on return.
- [x] `play.ron` reads `/scene/data/...`; no test reads cells for behaviour.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: sidebar view from `fixtures`-built content (rows appear on unlock); header view.
- Harness: click a sidebar row opens the page; keys reach every row.
- View snapshot: `ShellView` golden for a fresh world.
- `play.ron`: title → New → `shell`.

## Completion notes

**What was done.**

- `shell/mod.rs`: `Shell: Screen<Data>` (name `shell`) owns the
  `Session`, the `UiState`, the last `ShellView` and the content it was
  moved onto. `update` in the order of architecture §13.4: hot-reload
  re-map, the tools' cheat channels, `session.frame(ticks,
  clock::now_ms())` with the save written when `save_now` says, the
  view built, input turned into intents, intents run, the view built
  again (so the tools' scene shows the frame's outcome). `Cancel` at the
  top level saves and pushes the engine's `PauseMenu`; its "Back to the
  title" (`RunChoice::Title` in `uncovered`) saves again and pops. Time
  under the menu is credited by the wall clock's gap when the shell is
  back on top (0402's `Session::frame`). `state_hash` is the world's.
  It replaces 0402's stand-in everywhere: `session::open`, the system
  hook, the crash record and the Harness tests (`session/screen.rs` is
  deleted, with its `session.*` text keys).
- `shell/state.rs` (`UiState`: page, tab per page, focus, the sidebar's
  `ListCursor`, folded groups, scrolls, selection, modal, toasts,
  floaters, log), `shell/intent.rs` (`PageRef`, `Intent`, `SelectRef`,
  `ModalOpen`, and the routing table: `page_view`, `page_regions`,
  `page_action`, `page_pointer`, `shortcut`), `shell/focus.rs` (`Focus`
  regions, `NextRegion`/`PrevRegion` round the regions, Up/Down/Confirm
  in the sidebar, Right to the body and Left back when the body has no
  use for it; hover moves the focus only on frames the pointer moved).
- `view/mod.rs`: `ShellView`, `PageView` (all sixteen variants, empty
  bodies), `ModalView`, `ToastView`, `FloaterView`, `IconRef`, `Level`,
  `StackChip`, `ToolChip`, `ButtonView`, `HelpSpan`, `FocusView`; all
  `Serialize + PartialEq`, `JsonSchema` under `tools` (schemars, optional).
  `view/sidebar.rs`: rows from content (groups by `sort`, pages shown
  once a hosted skill has an unlocked action, the combat page once an
  area can be entered, sheets and Character always), the lead skill's
  `Level`, the active page, the fixed rows, the Brawn/Wits/Spirit means
  with two decimals, `SidebarParts` (title, list, rule, footer).
  `view/header.rs`: title, icon, lead skill (whole and six decimals),
  coins, bank slots, the active strip (working, fighting, resting, dead:
  done/total steps and time left) and the stamina, hunger and Rested
  meters.
- Painters `skin/glyph/{shell,sidebar,header}.rs` over the `Skin`
  primitives (so a picture skin swaps icons): the sidebar's rows are
  `SIDEBAR` hits (item = row), the header one `HEADER` hit; the page is
  an empty panel until its page ticket. `GlyphSkin::game()` reads the
  icon file once.
- `stages::start` makes a new world (seed from the clock, the fixed seed
  without one), saves it and returns the shell; the title's New game
  uses it. `stages::tools()` adds `with_scene::<Shell, ShellView>("idle
  shell", ..)`. `shell/cheats.rs` (tools builds): `cheat_away_1h`,
  `cheat_kit_slice`, `cheat_skill_50`, read from `ctx.debug_view.on()`
  by explicit id, run once and turned off.
- `Text::over(ctx, content_text)` so views read a world's own content
  text; `Fmt::decimal()`. UI keys `shell.*` and the fixed pages' names in
  `en.ron`.
- Tests: unit tests of the sidebar (rows on unlock, folding, levels,
  marks, parts), the header (page, skill, coins, bank, the strip), focus
  steps, `UiState`, the routing table and the cheats; Harness tests
  (New game opens the shell on the content's pages; clicking each
  sidebar row's hit opens its page; Left/Right/Shift+Tab and Down reach
  every row and Confirm opens each page; Confirm folds a group; the
  shortcuts; Cancel saves and pauses, no time passes under the pause
  menu without a clock, Resume goes on; the cheat channels); the
  `ShellView` golden of a fresh world on the rules' tiny content
  (`tests/views/shell_fresh.ron`, `UPDATE_VIEWS=1`, marked generated in
  `.gitattributes`; the title is replaced by its key in it, AGENTS.md
  rule 14); `play.ron`: New game opens `shell` on `woodcutting`.

**Deviations.**

- Fixed rows are Bank, Shop, Log and Settings: Character is the
  content's page in its group (shown always, like the skill sheets),
  and Homestead joins with its ticket. `Intent::Fold(group)` added for
  the folding headers. The characteristics' sets are listed by id
  (Brawn, Spirit, Wits): content gives them no order. Rested shows 0
  until the buffs system (0441); the spark marker is false until 0440.
  `docs/architecture.md` §13.5-§13.6 follow the code.
- Events become toasts and the log in 0405; a refused command is
  dropped silently until then.
- The pause-menu credit is covered by 0402's `Session` clock tests; the
  Harness has no clock (installing one is process-wide), so its test
  checks only that no time passes under the menu without one.
- No GDD change: the shell is the screen family the design already
  describes (`docs/design/ui.md`).
- Size: about 1,400 estimated, about 2,860 changed lines counted (the
  golden is generated), half of them tests; the views' and the routing
  table's declarations of every page kind account for most of the rest.

**Engine gaps** (in `engine-notes.md`): a screen can't read the game's
files from its `Ctx` (the icon file is read once through
`game().bundle()`); the engine's `PauseMenu` has no Options or Key
bindings row and takes no rows of the game's. The views' `name` fields
are the player's words already, so the painters carry `check-text: not
a data name` markers.

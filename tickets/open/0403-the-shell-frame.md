---
id: "0403"
title: The shell frame
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0205", "0402"]
nick_input: none
completed:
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

**Mouse only** (Nick, 2026-12-20, ticket 0010;
[ADR-0011](../../docs/adr/0011-mouse-only-no-keyboard-shortcuts.md)):
no keyboard shortcut, focus, key path or help row naming keys; every
control is a click, and Harness tests click. Where this ticket's text
below still says keys, ADR-0011 wins; ticket 0408 removes whatever a
merged ticket added for the keyboard.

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
   skin `skin::chosen` gives at start (0501: the picture skin when the
   private `skin/icons.ron` names pictures, else the glyph skin; painters
   call the `Skin` trait, never a glyph skin's own method), `state_hash`
   = the world's hash.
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

- [ ] New game opens the shell; the sidebar lists the slice pages from content; the header shows coins and bank slots.
- [ ] Clicking a sidebar row opens its page.
- [ ] The header's Menu button autosaves and opens the engine's pause menu; time away in it is credited on return (ADR-0011: not `Cancel`).
- [ ] `play.ron` reads `/scene/data/...`; no test reads cells for behaviour.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: sidebar view from `fixtures`-built content (rows appear on unlock); header view.
- Harness: click a sidebar row opens the page; a click on the Menu button opens `pause`.
- View snapshot: `ShellView` golden for a fresh world.
- `play.ron`: title → New → `shell`.

## Completion notes

*(Filled in by the session that completes the ticket.)*

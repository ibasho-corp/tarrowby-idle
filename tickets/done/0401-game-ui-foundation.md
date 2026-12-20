---
id: "0401"
title: Game UI foundation
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-19
---

# 0401 — Game UI foundation

## Context

The game draws on a 960×540 console of 6×12 cells with Terminus 12 at
integer scale; pages build plain views and a skin paints them; every
click has a key path and no key is written in code
([ADR-0008](../../docs/adr/0008-one-root-shell-views-as-data-graphics-as-a-skin.md),
[ADR-0009](../../docs/adr/0009-a-960x540-console-mouse-first-with-key-paths.md);
[`docs/architecture.md`](../../docs/architecture.md) §13.5, §13.6, §13.7,
§2.2). This ticket lays the base the shell (0403) and every page paint on.
It can start before the rules: it merges after 0100's CI is in place.

## Nick input

None. The console size is ticket 0003's default (D02); if the
`frame-png` proof fails, this ticket switches to the fallback
(`ConsoleSpec::text(160, 45)`, 1280×720, `scale: fit`) by itself and
records it in 0003.

## Scope

**In** (build plan T03): Console 960×540 at 6×12 (`CONSOLE`, `shuyi.ron`
targets), Terminus 12 BDF in `files-src/` and the re-baked atlas, a
`frame-png` proof of the title and a sample panel (fallback to
`text(160, 45)` 1280×720 `fit` recorded in D02 if it fails);
`shell/layout.rs`; `fmt.rs` over raw scaled integers with text-key
suffixes; long-form `ActionSet` + `keymap.ron`; palette roles; `Skin`
trait and `GlyphSkin` primitives (frames, pixel bars, pips, icons from
`files/skin/glyphs.ron`); `main.rs` → `game::run()`; layout and fmt tests.

**Out (do not do):**
- The shell screen, views and pages (0403 on). The clock (0402; `run()`
  only gets the hook point here).

Files touched: `crates/game/src/{lib.rs,main.rs,stages.rs (Action only),actions.rs,fmt.rs,shell/layout.rs,skin/mod.rs,skin/glyph/mod.rs}`,
`crates/game/files/{keymap,palette,en}.ron`, `files/font/**`,
`files/skin/glyphs.ron`, `files-src/ter-u12*.bdf`, `shuyi.ron` (targets,
font_atlas).

## Implementation steps

1. `lib.rs`: `CONSOLE = ConsoleSpec { cols: 160, rows: 45, cell_w: 6,
   cell_h: 12 }`, module list, `pub fn run()`; `main.rs` calls
   `game::run()`. `shuyi.ron` targets `desktop`/`web`: `frame: (960,
   540), scale: integer, text_px: 12`.
2. Font: Terminus 12 (`ter-u12n.bdf`, `ter-u12b.bdf`; check its license
   is permissive and add the `THIRD_PARTY_ASSETS.md` row) in
   `files-src/`, baked with `cargo shuyi font-atlas`; `required_glyphs`
   inside Terminus's repertoire (stars, locks, badges are pixel pips and
   `Overlay`s, never glyphs).
3. Proof: `cargo shuyi frame-png` of the title and a sample panel;
   pictures into the private repository (`docs/pictures/`), never this
   one. If unreadable, switch to the fallback and record it in 0003.
4. `shell/layout.rs`: `Size`, `Region` (`px`, `split_rows`,
   `split_cols`, `inset`), `ShellLayout::of(&GlyphBuffer)` from the
   buffer's size (header, sidebar 28 cols, page, help, toasts, modal; the
   diagram of §13.5).
5. `fmt.rs`: numbers (`1.2K`), skill (`43.271654`), QL (`71.38`), chance
   (`62%`), coins (`1s 20c 5i`), durations (`1h 05m`, `6.0s`) from raw
   scaled integers, suffixes from text keys (`en.ron`).
6. `actions.rs`: the long-form `Action` of §13.7 (`Ui(UiAction)`,
   `NextRegion`, `PrevRegion`, `NextTab`, `PrevTab`, `Toggle`,
   `ItemMenu` bound to `MouseRight`, `Bulk`, `Search`, `GoBank`, ...);
   `keymap.ron` with only the six UI actions required; `stages.rs`
   re-exports `Action`.
7. `palette.ron`: our roles (moss, bark, iron, parchment, ash, ochre; QL
   bands grey/green/blue/purple/orange/gold). Not Melvor's colors.
8. `skin/mod.rs`: `Skin` trait, `Ink` roles, `Look`, `FrameKind`;
   `skin/glyph/mod.rs`: `GlyphSkin` primitives (square frames, pixel
   bars via `Overlay`, pips, `icon()` from `skin/glyphs.ron`) recording
   hits with the `WidgetKey` constants of §13.6.

Estimated size: about 1,500 changed lines.

## Acceptance criteria

- [x] The game runs at 960×540 (or the recorded fallback) with crisp integer scaling — on the recorded fallback, 1280×720 at `integer` (see the notes); the `frame-png` picture is made, and goes to the private repository's `docs/pictures/pr/0401/` with the PR (this session pushes nothing).
- [x] `ShellLayout::of` reads the buffer size, never constants.
- [x] `fmt` covers every format above, with suffixes from text keys.
- [x] `cargo shuyi lint` passes (`SH2101`: no key named in code or text).
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system — no system change (the private `docs/` holds no GDD yet).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: layout regions for 160×45 and the fallback; every `fmt` case including rounding and large values.
- Look: one `frame-png` golden of the sample panel (the only test that reads cells).

## Completion notes

What was done:

- `lib.rs`: `CONSOLE` (one constant; the game's `BasicGame` is built on
  it), the module list, `run()` as the binary's one entry with the hook
  point for 0402's clock; `main.rs` calls `game::run()`.
- `actions.rs`: the long-form `Action` of §13.7 (`Ui(UiAction)` and the
  thirteen shortcuts), only the six moves required, the engine's fixed
  keys read from `UiAction::fixed_keys` (no key named in code), each
  action labelled `key_bindings.action.<name>` as `action_set!` would;
  `stages::Action` re-exports it, and the title uses `Action::CONFIRM` /
  `CANCEL`. `keymap.ron` binds every shortcut (`ItemMenu` on
  `MouseRight`, `Bulk` on `Shift`), and lists the pad-less ones with `[]`.
- `shell/layout.rs`: `Size`, `Region` (`px`, `split_rows`, `split_cols`,
  `inset`, `centered`), `ShellLayout::of(&GlyphBuffer)` (sidebar 28 cols,
  header 3 rows, page, help row, toasts, modal: the §13.5 diagram), from
  the buffer's size; `shell/mod.rs` declares it for 0403.
- `fmt.rs`: `Fmt` over raw scaled integers, with the decimal mark and
  every suffix from `fmt.*` text keys: counts (`1.2K`), skill
  (`43.271654`, and its parts for dim decimals), gains (`+0.022230`), QL
  (`71.38`), chance (`62%`, `4.5%`, `<0.1%`), coins (`1s 20c 5i`, gold to
  iron), durations from steps, seconds or tenths (`6.0s`, `3m 20s`,
  `1h 05m`, `2d 03h`). Every value is cut, never rounded up.
- `skin/mod.rs`: `Ink` (moss, bark, iron, parchment, ash, ochre, the six
  QL bands, a well, and the engine's roles), `ql_band`, `Look` (the
  palette's roles read once), `FrameKind`, the `widget` keys of §13.6,
  the `Skin` trait's primitives and `target` (a hit over a region).
  `skin/glyph/mod.rs`: `GlyphSkin` from `files/skin/glyphs.ron` (checked
  roles, an `unknown` row): square frames (double for a modal), pixel
  bars under the glyphs, pixel pips, glyph icons.
- `palette.ron`: our earthy look for the engine's colours and the game's
  roles; `en.ron`: the Key bindings labels and the `fmt.*` keys;
  `shuyi.ron`: targets and the glyphs the skin needs in `required_glyphs`
  (all already in the atlas, so it needed no re-bake).
- Tests: actions, every layout region on 160×45 at both cell sizes and a
  sweep of sizes (tiling, overlays inside the page), every `fmt` case
  with rounding and extreme values, inks and bands, the palette has every
  role, every primitive, the icon file's glyphs are in the font; the
  look golden `tests/looks/sample_panel.txt` (a text snapshot of a sample
  panel painted with every primitive from the public files only: the
  only test that reads cells; `UPDATE_LOOKS=1` writes it).

Deviations:

- **The console is the fallback, 1280×720 (160×45 cells of 8×16,
  Terminus 16).** The Terminus 12 BDF isn't in the repository or on the
  machine, and fetching it is a download that waits for Nick's OK, so the
  6×12 proof couldn't be made; the ticket's fallback applies, recorded in
  0003 (whose follow-up is now "if A: add the font and switch"). The
  `frame-png` of the title at 1280×720 reads well. No new third-party
  asset, so `THIRD_PARTY_ASSETS.md` is unchanged.
- **The fallback's scale stays `integer`**, not `fit`: a game on the
  short path can't change its default scale (`engine-notes.md`); `fit`
  remains the player's option.
- **The `Skin` primitives take a `&Look`, not `&Ctx<Data>`:** the colours
  are all they read, and tests then paint without a context; `Look::of`
  reads it from the context once a frame. `paint(&ShellView, …)` and
  `IconRef` come with the views (0403): `icon` takes the id and an
  optional ink, which an `IconRef` holds.
- The sample panel's proof is the text golden, not a picture: `frame-png`
  pictures screens, and no screen shows a panel before 0403. The title's
  picture is the PNG proof.
- No bold face (`ter-u16b`): nothing asks for bold text yet.

Engine gaps (each in `engine-notes.md`): number and duration styles
(engine#4129: `fmt.rs`); optional actions and a `pad` that must list
every action (engine#2429: the long form, `[]` rows); layout (engine 2329:
`shell/layout.rs`); new: a short-path game can't default to `fit`.

Engine friction: estimate 600 production lines (a console, a key set, a
palette and the skin's primitives with the engine's layout and number
styles), measured about 1,080 (1.8×): under 2×; signals: workaround yes
(the three known gaps above, already filed), third copy no, budget no.

GDD: no system change.

### For the next playtest

Nothing for the playtest: no rule of play changes. The default shortcut
keys (Tab / Shift+Tab regions, e / q tabs, f start-stop, m or the right
button the item menu, Shift whole stack, / search, b, p, c, k, l pages)
and the palette's colours are the agent's starting choices, all data.

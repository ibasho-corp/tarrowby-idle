---
id: "0401"
title: Game UI foundation
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: []
nick_input: none
completed:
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

- [ ] The game runs at 960×540 (or the recorded fallback) with crisp integer scaling; `frame-png` pictures are in the private repository.
- [ ] `ShellLayout::of` reads the buffer size, never constants.
- [ ] `fmt` covers every format above, with suffixes from text keys.
- [ ] `cargo shuyi lint` passes (`SH2101`: no key named in code or text).
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (the screen family is described in the GDD's UI part).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: layout regions for 160×45 and the fallback; every `fmt` case including rounding and large values.
- Look: one `frame-png` golden of the sample panel (the only test that reads cells).

## Completion notes

*(Filled in by the session that completes the ticket.)*

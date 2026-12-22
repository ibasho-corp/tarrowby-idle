---
id: "0503"
title: Every page in the picture skin, its art drawn large, and a gallery to see it
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0408", "0501", "0502"]
nick_input: none
completed: 2026-12-21
---

# 0503 — Every page in the picture skin, its art drawn large, and a gallery to see it

## Context

0501 made the picture skin and 0502 the first bought art, but the screens
of 0403 to 0408 still paint with `GlyphSkin::game()`, and the game's pin of
the private files is older than the art. Nick wants a demo that looks
beautiful, with real art. Architecture §13.6, ADR-0008,
[`docs/design/ui.md`](../../docs/design/ui.md) §2.

## Nick input

None. (The look stays his to judge from the pictures.)

## Scope

**In:**
- `private.rev` at the private `main` that holds the art.
- Every screen paints with `skin::chosen`'s skin.
- Icons drawn large where there is room: cards, recipes and their detail,
  bank slots and the picked item, shop offers, creatures and fighters.
- The layouts that need it for picture frames: titles and close marks
  inside a modal's frame, text clear of a frame's edge, a modal darkening
  the page's pictures.
- `scripts/gallery.sh`: every page and state as pictures, by one command.

**Out (do not do):**
- New art, a title picture, backgrounds, animation, sounds.
- Any rule, number or word of the game.

## Implementation steps

1. `skin::of`, and the shell, the menu and the title through it.
2. `Region::framed`, `icon_over`, the painters' layouts.
3. The `show_` debug channels and the gallery; look at every picture.

Estimated size: about 1,100 changed lines.

## Acceptance criteria

- [x] No screen names the glyph skin; a test plays the game over test art
  and reads the sprites of the title, the shell and the menu.
- [x] Every icon id the views name has a picture (207 of 207).
- [x] A modal covers and darkens the page's pictures.
- [x] The public files alone still paint every page, with glyphs.
- [x] One command draws every page, and refuses to draw into this
  repository.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: `shell::layout::tests` (`framed`), `shell::cheats::tests` (the
  `show_` channels).
- Integration: `tests/it/picture.rs` (every screen through the skin, the
  modal over pictures).

## Completion notes

- **Done:** `skin::of(&ctx.game)` gives a screen the skin of its files,
  chosen once and kept while the content is the same; the shell, the
  game's menu and the title's frame use it. The painters lay out for
  either skin and give pictures whole zooms: cards 64 pixels (three to a
  row, nine rows high), recipes and offers 32, bank slots 48 (10 × 5
  cells, eight to a row), the picked item and recipe 96, creatures 48, and
  the two fighters 160, side by side.
- **The gallery:** `bash scripts/gallery.sh <folder> [name...]`, 32
  pictures through `frame-png` and the tools' debug channels. New ones:
  `show_confirm`, `show_quantity`, `show_full`, `show_toasts`;
  `cheat_away_1h` now waits for the clicks asked for with it.
- **No icon id was missing:** the ids of 0404 to 0408 are all in the
  private `icons.ron`.
- **The card frame:** the kit's slot has notches at its top corners and a
  plum middle that hides quiet text. The private pull request 16 fixes it
  (same ids and borders); this ticket's pin is the private `main` before
  it. Once it is merged, move the pin and add the modified card to the row
  in `THIRD_PARTY_ASSETS.md`.
- **Deviations:** the toasts' box is wider (46 cells), as a refusal's
  words were cut.
- **Follow-ups:** 0409 (the away report says 0 made for a gathering run).
- GDD: no system change (the look only).

### For the next playtest

- Three large cards to a row rather than four small ones; eight bank slots
  to a row rather than fourteen.

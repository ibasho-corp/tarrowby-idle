---
id: "0502"
title: "The first art drop: icons, UI frames and creatures from the owner's itch packs into the private repository, with credits"
type: content
milestone: M1 Vertical slice
model: fable-5.2 / gpt-6-astra
effort: medium
status: done
blocked_by: ["0501", "0008"]
nick_input: setup
completed: 2026-12-19
---

# 0502 — The first art drop: icons, UI frames and creatures from the owner's itch packs into the private repository, with credits

## Context

Nick wants real bought itch.io art in the first playable milestone, not
glyphs. 0501 built the picture skin: it draws a picture for each icon id
the private `files/skin/icons.ron` names and a nine-slice for each frame
kind, and the glyph for the rest
([`crates/game/src/skin/picture.rs`](../../crates/game/src/skin/picture.rs),
whose module docs show the file's every field). This ticket fills it: the
second half of plan id T48
([`docs/plan/build-plan.md`](../../docs/plan/build-plan.md)), moved into
M1. 0008 picks the art family (the default: the Raven Fantasy icons and
their UI kits); Nick's library of bought packs may fill gaps (he
prefers bundles with broad coverage).

Bought files live only in the private repository
(`ibasho-corp/wurmvor-idle-assets`): its `library/` holds the packs as
they came, its `files/skin/` the pictures the game draws (AGENTS.md, *The
private files*; the `content-change` and `shuyi-private-files` skills).
No bought file, cut-out sprite or picture of the game ever goes in this
public repository.

## Nick input

**Setup:** before any download, Nick says OK to downloading the agreed
files (the packs 0008 settles, and any from his library), from his own
itch.io account, signed in by him. The agent never signs in, buys or
accepts a license for him; it names each file (pack, file name, size)
and waits for his yes.

## Scope

**In:**
- Download the agreed packs' files, with Nick's OK, into
  `private/library/<seller>/<pack>/` as they came, with their license
  text (`cargo shuyi private-assets --library`).
- Pick and cut what the slice needs into `private/files/skin/`: an icon
  for every icon id the slice's views name (`files/skin/glyphs.ron`'s
  ids: coins, spark, the fixed pages, and the slice's skills, items,
  tools and stations as 0301 adds them), the four frame kinds (panel,
  card, focus, modal) as nine-slice pictures, and the slice's four
  creatures. Whole sheets may be kept and cut by `icons.ron`'s sheet
  description (cell size, origin, gap, index) instead of cutting files.
- Write `private/files/skin/icons.ron` in 0501's format; every icon id
  it names has a glyph row (`files/skin/glyphs.ron`), which the loader
  checks.
- `THIRD_PARTY_ASSETS.md` rows (seller, pack, the store's license as it
  states it, the date bought, AI-assisted or not, what it is used for)
  and the credits (`files/credits.ron`, the `shuyi-ship` skill), in the
  public PR.
- `cargo shuyi check-leaks` before every commit; pictures of the result
  (`cargo shuyi frame-png`) only in the private repository's
  `docs/pictures/pr/0502/`.
- Move the pin (`cargo shuyi private-assets --pin`) once the private PR
  is merged.

**Out (do not do):**
- Buying anything, or downloading without Nick's OK.
- Any bought file, cut sprite, sheet or picture of the game in this
  public repository.
- Code changes to the skin (a gap found in it is a new ticket).
- Icons for M2's skills and items (their content tickets).

## Implementation steps

1. Ask Nick's OK with the list of files (pack, file, size); wait for it.
2. `cargo shuyi private-assets --library`; a private branch
   `t0502-first-art-drop` made with `--no-track`.
3. Download into `private/library/`; pick the slice's icons, frames and
   creatures; cut or name them by sheet cells into
   `private/files/skin/`.
4. Write `private/files/skin/icons.ron`; run `cargo test -p wurmvor-idle`
   (`the_files_load` loads the chosen skin and names every problem by file
   and line) and `cargo shuyi check`.
5. `cargo shuyi frame-png` pictures of the title and a sample panel into
   `private/docs/pictures/pr/0502/`.
6. The private PR; once Nick merges it, the public PR: the pin move,
   `THIRD_PARTY_ASSETS.md` rows, the credits, this ticket to `done/`.

Estimated size: the public PR about 150 changed lines; the private one
the art plus about 150 lines of `icons.ron`.

## Acceptance criteria

- [x] Every file downloaded was named to Nick and OK'd first. (This
  ticket downloaded nothing: every pack was already bought by Nick and
  filed in the private repository's art branches, which the private PR
  merges.)
- [x] `private/files/skin/icons.ron` names a picture for every icon id
  of the slice and the four frame kinds; `the_files_load` passes with
  the private files. (All 207 ids of the slice's `glyphs.ron`, ticket
  0301's. Checked on `main` with 0301's glyph rows laid in, since 0301
  isn't merged yet: on `main` alone the loader rightly says those ids
  have no glyph row. So the pin moves after 0301.)
- [x] `THIRD_PARTY_ASSETS.md` has a row per pack and the credits name
  each; `cargo shuyi check-leaks` passes. (One pack is used: Clockwork
  Raven's.)
- [x] No bought file or picture is in this repository's diff.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system. (No game system.)
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Integration: `the_files_load` and `tests/it/picture.rs` with the
  private files checked out (CI checks them out).

## Completion notes

- **The private PR** (`ibasho-corp/wurmvor-idle-assets`, branch
  `art-drop-slice`) merges the four art branches (Raven, Cyangmou, the
  packs copied from Visions, Mega Tiles) and adds `files/skin/icons.png`
  (207 icons of 16 × 16, one cell per id), `files/skin/frames.png` (the
  four frame kinds) and `files/skin/icons.ron`, all written by
  `docs/art/build_skin.py` from `library/`. `docs/art/slice-picks.md`
  records each pick: id, pack, file, why.
- **Every icon is Clockwork Raven's.** Pages and sidebar rows show their
  lead skill's signature tool (hatchet, pickaxe, shovel, rod, saw,
  anvil…); skills show their tool or their work; items, creatures and
  the area have their own. Frames: stitched leather panels, dark slots
  with a copper rim for cards, a gold focus rim and a heavy leather
  modal, all at 2x.
- **Deviations from the plan:**
  - The creatures are Raven's animal heads, not battlers. The bought
    battler packs (Mega Tiles, ELV) have no rat, their boar and bear are
    monsters, and at 64 to 100 px the skin would draw them at 1x,
    overflowing every icon place on the slice's screens.
  - No parchment-filled frames: the skin draws text in the palette's
    light ink, which a parchment middle would swallow, so every frame
    keeps a dark middle.
  - Cyangmou's, ByteWright's and Barely Games' packs aren't used: their
    licences forbid putting the files into an AI model, so the agent
    never opened them.
  - The pictures of the result are kept outside both repositories.
  - `the_files_load` was checked on `main` with 0301's glyph rows laid
    in, because 0301 isn't merged yet.
- **A test fix:** `tests/it/picture.rs` laid its test icon file over the
  game, but the private files are read before every other layer, so
  with the bought art checked out its two layer tests read the private
  `icons.ron` instead and failed. They now replace the private layer
  with an empty one. This had to land before the pin moves.
- **The pin isn't moved here.** `private.rev` moves with
  `cargo shuyi private-assets --pin` once the private PR is merged, and
  only after 0301's glyph rows are on `main`.
- **Follow-ups (suggested, not filed):** dark ink on parchment frames, a
  skin change for the design's parchment page panels; a portrait id for
  a combat page with a large creature place, to bring in battlers; 0008
  can be closed, since Nick bought the Raven collection.

GDD: no system change.

### For the next playtest

Nothing for the playtest: no rule changed. The look is the owner's to judge
once the shell (0403) draws it: the frames, the 1x sidebar icons, and the
animal heads as creatures.

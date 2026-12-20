---
id: "0502"
title: "The first art drop: icons, UI frames and creatures from the owner's itch packs into the private repository, with credits"
type: content
milestone: M1 Vertical slice
model: fable-5.2 / gpt-6-astra
effort: medium
status: todo
blocked_by: ["0501", "0008"]
nick_input: setup
completed:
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

- [ ] Every file downloaded was named to Nick and OK'd first.
- [ ] `private/files/skin/icons.ron` names a picture for every icon id
  of the slice and the four frame kinds; `the_files_load` passes with
  the private files.
- [ ] `THIRD_PARTY_ASSETS.md` has a row per pack and the credits name
  each; `cargo shuyi check-leaks` passes.
- [ ] No bought file or picture is in this repository's diff.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Integration: `the_files_load` and `tests/it/picture.rs` with the
  private files checked out (CI checks them out).

## Completion notes

*(Filled in by the session that completes the ticket.)*

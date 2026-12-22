---
name: content-change
description: Use when a ticket edits, adds, renames or removes a file in the private repository (`private/files/`, the GDD or research notes in `private/docs/`, bought art, PR pictures), or when `private.rev` conflicts. Covers this game's names and rules on top of shuyi-private-files (read it first). Not for the engine (engine-change).
metadata:
  version: "1.0"
---

# Change the private files

**Read [`shuyi-private-files`](../shuyi-private-files/SKILL.md) first.** It
holds the steps: the checkout, a branch there made with `--no-track`,
never pushing the private `main`, pushing by the branch's full name, the
private pull request, moving `private.rev` with `cargo shuyi
private-assets --pin` once it is merged, and two pull requests that both
move the pin. This game uses the template's names as they are
(`private/`, `private.rev`, `private/files/`, `private/docs/`); this skill
holds only what is this game's.

## What goes where

| Path in `private/` | Holds |
| ------------------ | ----- |
| `files/` | Files laid over `crates/game/files/`: bought art the game uses (icons, sprites, sounds), and data the public repository must not show |
| `docs/gdd/` | The game design document (AGENTS.md rule 11); its `README.md` says which part covers what |
| `docs/research/` | Research notes: facts gathered from Wurmpedia and player sheets, each with its source page (AGENTS.md rule 13) |
| `docs/pictures/pr/<NNNN>/` | A PR's pictures (`cargo shuyi frame-png`, `clip`): never committed to the public repository |
| `library/` | Bought packs as they came (`--library`), never built |

The private repository is
[`ibasho-corp/tarrowby-idle-assets`](https://github.com/ibasho-corp/tarrowby-idle-assets).

## This game's rules

- **One ticket, two pull requests.** The private pull request goes on a
  branch named like the game's (`t<NNNN>-<slug>`); each PR names the
  other; Nick merges the private one first, then the game PR's
  `private.rev` move. The game's CI reads the old pin until then.
- **Bought art** needs its row in `THIRD_PARTY_ASSETS.md` (public: the
  seller, the pack, the license as the store states it, the date bought)
  and its credit, in the game's PR of the same ticket. Its files and
  license text stay private.
- **Research notes are ours to read, not to ship.** They may quote a
  source briefly to record a fact; the game's data and text restate it in
  our own words and numbers, with the MMO's invented names renamed
  (AGENTS.md rules 13 and 14). No player sheet is committed whole, in
  either repository: record the facts you took and where from.
- **The GDD** is written as the game's rules in our own words, never as
  Nick's quotes (those are in `docs/design/`).
- `cargo shuyi check-leaks` before every commit (AGENTS.md, *The private
  files*).
- Without access to the private repository: a `Harness problems:` line
  in the PR body (AGENTS.md rule 12), and a ticket for the private part.

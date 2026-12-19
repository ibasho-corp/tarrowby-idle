# Third-party assets

Every non-crate third-party item shipped with the game (fonts, images,
icons, audio, vendored files) is listed here (AGENTS.md rule 6). Rust
crates are checked by `cargo deny` (`deny.toml`) and their notices go into
every package's `NOTICES.txt` by `cargo shuyi export`.

Only permissive licenses are allowed: no copyleft, no non-commercial,
nothing that costs money per copy. **Bought art** is allowed under its
store license and is listed here too, with the seller, the pack, the
license as the store states it, the date bought, and whether it is
AI-assisted; its files and license text live only in the private
repository (`private/library/`, `private/files/`), never in this public
one. For every other item the license text is committed next to the item,
and named in `shuyi.ron`'s `notices` when a package ships it.

A new row comes with its credit in the same PR (the `work-ticket` skill).
Nothing from Wurmpedia, the MMO it documents, or Melvor Idle is ever an
asset of this game (AGENTS.md rules 13–15).

## Shipped

| Item | Where | Author / source | License | License text |
| ---- | ----- | --------------- | ------- | ------------ |
| Terminus Font 4.49.1 (`ter-u16n`), as the font atlas | `crates/game/files/font/`, from `files-src/ter-u16n.bdf` | Dimitar Toshkov Zhekov, <https://terminus-font.sourceforge.net/> | SIL Open Font License 1.1 | [`crates/game/files/font/Terminus-LICENSE.txt`](crates/game/files/font/Terminus-LICENSE.txt) |

The menu sounds in `crates/game/files/sfx/` are the template's own
(`credit: Own` in `audio.ron`), not third-party.

## Bought art (files private)

| Pack | Seller | Store license | Bought | AI-assisted | Used for |
| ---- | ------ | ------------- | ------ | ----------- | -------- |
| *(none yet: the first purchase is a `05xx` ticket)* | | | | | |

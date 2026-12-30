# Architecture Decision Records

Technical decisions live here. **Game-design** decisions (skills, items,
progression, the look) are Nick's and live in
[`docs/design/`](../design/README.md) instead.

An ADR is never edited to change its meaning after it is `Accepted`. To change a
decision, write a new ADR that supersedes it and set the old one's status to
`Superseded by ADR-NNNN`. Use the `write-adr` skill; copy
[`0000-template.md`](0000-template.md).

| ADR | Title | Status |
| --- | ----- | ------ |
| [0001](0001-replicate-visions-of-shuyis-process.md) | Replicate Visions of Shuyi's process on this game | Accepted |
| [0002](0002-wurmpedia-as-a-fact-source-never-copied-text.md) | Wurmpedia as a fact source, never as copied text | Accepted |
| [0003](0003-pure-rules-crate-and-time-as-a-command.md) | The rules are a pure turn-rules crate, and time is a command | Accepted |
| [0004](0004-event-to-event-time-and-away-equals-live.md) | Time moves event to event, and away play equals live play | Accepted |
| [0005](0005-decimal-fixed-point-units-and-numbers-as-text.md) | Decimal fixed-point units; content writes numbers as text | Accepted |
| [0006](0006-content-as-data-with-dense-and-string-ids.md) | Content is data, with dense ids in the rules and string ids outside them | Accepted |
| [0007](0007-string-keyed-saves-with-value-migrations.md) | Saves are a string-keyed envelope with value migrations | Accepted |
| [0008](0008-one-root-shell-views-as-data-graphics-as-a-skin.md) | One root Shell screen; views are data and graphics are a skin | Accepted |
| [0009](0009-a-960x540-console-mouse-first-with-key-paths.md) | A 960×540 console at 6×12 cells, mouse first with a key path for everything | Accepted; partly superseded by ADR-0011 (decision 2, the key paths) |
| [0010](0010-the-title-is-one-variable-and-names-are-renamed.md) | The title is one variable; the source MMO's and Melvor's names are renamed | Accepted |
| [0011](0011-mouse-only-no-keyboard-shortcuts.md) | Mouse only: no keyboard shortcuts | Accepted; partly superseded by ADR-0012 (decision 1, the engine's pause menu) |
| [0012](0012-the-menu-button-opens-the-games-own-menu.md) | The Menu button opens the game's own menu | Accepted |
| [0013](0013-one-kit-of-primitives-in-pixels.md) | Painters draw with one kit, in pixels | Accepted |
| [0014](0014-music-is-played-from-a-folder-the-build-lays-out.md) | The music is private files, laid beside the game by the build | Accepted |
| [0015](0015-one-ground-for-the-systems-to-come.md) | One ground for the systems to come | Accepted |
| [0016](0016-what-stands-still-is-painted-once.md) | What stands still is painted once | Accepted |
| [0017](0017-each-screen-reads-the-pointer-through-a-gate.md) | Each screen reads the pointer through a gate | Accepted |
| [0018](0018-worth-in-hundredths-paid-in-whole-copper.md) | A thing's worth is counted in hundredths, and paid in whole copper | Accepted |
| [0019](0019-plain-copies-of-single-things-are-counted.md) | Plain copies of single things are counted | Accepted |
| [0020](0020-a-stored-save-is-packed.md) | A stored save is packed: deflate, in base 85 | Accepted |
| [0021](0021-a-stack-keeps-its-units-by-whole-quality.md) | A stack keeps its units by whole quality, and saves them in columns | Accepted |

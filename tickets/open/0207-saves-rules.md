---
id: "0207"
title: Saves (rules)
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0204"]
nick_input: none
completed:
---

# 0207 — Saves (rules)

## Context

A save is a string-keyed RON envelope: dense ids never reach disk, older
versions migrate as `ron::Value` steps, renames are content data, and
unknown ids are kept as orphans
([ADR-0007](../../docs/adr/0007-string-keyed-saves-with-value-migrations.md);
[`docs/architecture.md`](../../docs/architecture.md) §12). Storage and
the wall clock are the game's (0402).

## Nick input

None. Save version 1 is not frozen until ticket 0006 (D05, one character
per save by default) is answered and Nick keeps a playtest build.

## Scope

**In** (build plan T09): `save/{mod,dto,migrate}.rs`: `SaveFile`,
`to_text`, `from_text`, `WorldDto` with string ids, per-part
`to_dto/from_dto` for every M1 part, renames, orphans, `edited` hash
check, `SaveError`, the `ron::Value` chain (empty), dev golden fixtures
(`v1_fresh`, `v1_mid_gather`, `v1_mid_away`) marked unfrozen until D05 /
first playtest; round-trip property; save size test; soak (200 random
commands, reload each).

**Out (do not do):**
- Storage keys, autosave, export/import (0402). DTOs of later systems
  (each system ticket adds its own).

Files touched: `crates/rules/src/save/**`,
`crates/rules/tests/{saves/**,props/save.rs,soak.rs}`.

## Implementation steps

1. `save/mod.rs`: `SAVE_VERSION = 1`, `SaveFile` of §12 (`impl
   SaveFormat`), `SaveMeta`, `LoadNotes`, `SaveError`; `to_text`
   (compact RON) and `from_text` (read the version with
   `SaveHeader::<SaveFile>`; newer → `Newer` untouched; older →
   `migrate`; then DTO → `World`).
2. `save/dto.rs`: `WorldDto` with raw integers and string-keyed maps;
   `to_dto(&self, &Content)` / `from_dto(dto, &Content, &mut LoadNotes)`
   for every M1 part (skills, chars, familiarity, bank, equipped, coins,
   activity, settings, stats, upgrades, `next_instance`, `away`, `rng`);
   renames through `content.renames`; unknown ids → `orphans` (written
   back); a running action that no longer exists → `Idle` (`stopped`); a
   skill the save lacks starts at its `start`; hash mismatch → `edited`.
3. `save/migrate.rs`: `migrate(from, value)`: the empty chain, ready for
   v1 → v2.
4. Golden fixtures under `tests/saves/`: `v1_fresh`, `v1_mid_gather`,
   `v1_mid_away`, each with a header comment "unfrozen until the first
   kept playtest build (0006)".

Estimated size: about 1,300 changed lines.

## Acceptance criteria

- [ ] `from_text(to_text(w))` has the same hash as `w`; `to_text` is a fixed point.
- [ ] A newer version is refused without touching the text; an unknown item id survives a load and save as an orphan.
- [ ] A rename in content data maps an old id on load.
- [ ] A maxed fixture's save stays under 512 KB.
- [ ] The soak (200 random `legal_commands`, save and reload after each) keeps the hash.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (none).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: orphans, renames, `edited`, `Newer`, missing skill, vanished action.
- Property: `props/save.rs` round trip.
- Golden: the three fixtures load to known hashes. Soak: `tests/soak.rs`.

## Completion notes

*(Filled in by the session that completes the ticket.)*

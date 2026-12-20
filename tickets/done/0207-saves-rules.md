---
id: "0207"
title: Saves (rules)
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0204"]
nick_input: none
completed: 2026-12-19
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
   activity, body, settings, stats, upgrades, `next_instance`, `away`, `rng`);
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

- [x] `from_text(to_text(w))` has the same hash as `w`; `to_text` is a fixed point.
- [x] A newer version is refused without touching the text; an unknown item id survives a load and save as an orphan.
- [x] A rename in content data maps an old id on load.
- [x] A maxed fixture's save stays under 512 KB.
- [x] The soak (200 random `legal_commands`, save and reload after each) keeps the hash.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (none).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: orphans, renames, `edited`, `Newer`, missing skill, vanished action.
- Property: `props/save.rs` round trip.
- Golden: the three fixtures load to known hashes. Soak: `tests/soak.rs`.

## Completion notes

**What was done**

- `save/mod.rs`: `SAVE_VERSION = 1`; `SaveFile` (`impl SaveFormat`,
  `of`, compact `to_text`, `read`: the version alone first through
  `SaveHeader`, a newer one refused untouched, an older one through
  `migrate` as a `ron::Value`; `edited`); `SaveMeta` (wall times and the
  orphans the game hands back to the next save); `LoadNotes`;
  `SaveError`; `to_text(sim, made, &meta)` and `from_text(content,
  text)`.
- `save/dto.rs`: the `SavePart` trait (`to_dto(&self, &Content)`,
  `from_dto(dto, &mut Loader)`) and `Loader` (content, notes, orphans,
  the instances loaded; `skill`/`char`/`item`/`action` through
  `content.renames`, noted in `renamed`). `WorldDto` and the DTOs of
  every M1 part: skills and characteristics (micro-points by id),
  familiarity, bank (stacks, instances with enchants, splits, slots),
  equipped, coins, activity (all five kinds, `Resting` nested, timers as
  length and what is left), settings (pins), stats, upgrades,
  `next_instance`, away, `rng`. Unknown rows become orphans under a
  stable key (`skill:<id>`, `stack:<item>:<rarity>:<tier>`,
  `instance:<n>`, `enchant:<n>:<id>`, `split:`, `equipped:`,
  `familiarity:`, `pin:<action>:<tag>`); `WorldDto::adopt` puts earlier
  orphans back before a load, so a content rollback restores them. Work
  whose action, target or step is gone, or whose timer has no length,
  stops (`Idle`, `stopped`). A skill the save lacks starts at its start.
  Points and quality are clamped to their maximum; `next_instance` never
  falls to an instance's number.
- `save/migrate.rs`: `migrate(from, value)` with the empty chain
  (`OLDEST = 1`; before it `TooOld`, after this build `Newer`).
- Tests: `tests/saves/main.rs` with the golden fixtures `v1_fresh`,
  `v1_mid_gather`, `v1_mid_away` (each headed "unfrozen until the first
  kept playtest build (0006)", read with `include_str!`): known hashes,
  saved again as the same text, the worlds they name, and read through
  a `ron::Value` as the migrations will; newer, too old and damaged
  saves refused; a rename (item and skill); an orphan surviving a load
  and two saves and restored by a content rollback to the same hash;
  `edited`; a missing skill; a vanished action; a maxed save (130
  skills, 500 stacks, 100 instances, 300 familiarity rows) under 512 KB.
  `tests/props/save.rs`: any world (every part filled, all rarities,
  tiers, locks, pins, resting and dead) comes back with the same hash
  and world, and `to_text` is a fixed point. `tests/soak.rs`: 200 random
  legal commands on three seeds, saved and reloaded after each, keep the
  hash and play the same game as without reloading. Unit tests in
  `dto.rs` and `migrate.rs`.
- `docs/architecture.md` §12 brought in line with what was built.

**Deviations**

- The hash is `state_hash` of the saved `WorldDto`, not of `World`: a
  world's dense ids move whenever content adds a row, which would mark
  every save "edited" after a content change. It is checked on saves of
  the current version only (a migrated save's hash is of its old shape).
- The DTOs hold no enum variants (a kind is a string), because
  `ron::Value`, which the migration chain moves, has none: a test reads
  each fixture through a `Value`.
- Orphans travel in `SaveMeta` (which the game keeps beside the `Sim`
  and passes back to `to_text`, by reference); `from_dto` takes a
  `Loader` rather than `(&Content, &mut LoadNotes)`.
- `SaveFormat::NAME` is `"SaveFile"`, the struct's name, which is what
  RON writes when it names structs.
- Away and body: stacked on 0205 and 0206, the save holds the open away
  run (`AwayDto` with its `ReportDto`; the stop reason is a kind string
  and an id) and the body's stamina and hunger (`BodyDto`), both with
  `#[serde(default)]`. A report row whose id this content doesn't know
  is dropped rather than orphaned: the report is a summary of a run in
  progress. `v1_mid_away` now opens its run with `Away` and catches part
  of it up. A fight still saves as `"fighting"` until 0208 adds its
  DTO. The other stub systems (queue, buffs, rarity, projects, farm,
  ranch, tracks, kitchen) have nothing to save; each adds its field
  with `#[serde(default)]`.
- The size test builds the maxed `SaveFile` directly (no content of
  that size exists to make it from a `Sim`).
- No `play.ron` scenario: saves have no screen until 0402.

**Engine gaps** (`engine-notes.md`)

- None new. The migration chain and golden fixtures are the known
  workaround for engine 2110 (architecture §15).

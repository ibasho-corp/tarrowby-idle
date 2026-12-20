---
id: "0203"
title: Content schema core, loader and validation
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0202"]
nick_input: none
completed: 2026-12-19
---

# 0203 — Content schema core, loader and validation

## Context

Every skill, item, action and creature is data: one RON shape (`Pack`)
per file, merged in path order, with material templates, dense `u16` ids
in the rules and string ids everywhere else, and every problem reported
with file and line
([ADR-0006](../../docs/adr/0006-content-as-data-with-dense-and-string-ids.md);
[`docs/architecture.md`](../../docs/architecture.md) §6, §11, §13.1). The
engine has no row ids or decimal text yet (engine proposals P6, P7), so
the rules hold their own (§15).

## Nick input

None.

## Scope

**In** (build plan T04): `ids.rs` (`Names`, `Table`, ids),
`content/{mod,pack,expand,validate}.rs`; kinds chars, groups, pages,
skills, materials, items (incl. tool/equip/food stubs), actions
(Gather/Make), improve (shape), loot, creatures, areas, prefixes, shops,
tuning core/start, renames, text; template expansion with `{m}`,
`{m.var}`, `{M}`; every check of §11.3 1-7; `fixtures::tiny()`; game side
`content_files.rs`, `text.rs`, `stages::own` (`Own = Arc<Content>`); one
bad-file test per error kind.

**Out (do not do):**
- The kinds later systems fill (projects, tracks, crops, species,
  recipes, enchants, buffs stay as 0201 declared them).
- Real content files (0301); icon checks against glyphs (§11.3 #8 is the
  game's, with 0401's glyph file).

Files touched: `crates/rules/src/{ids.rs,content/**}`,
`crates/rules/tests/content.rs`, `crates/game/src/{content_files.rs,text.rs,stages.rs}`.

## Implementation steps

1. `ids.rs` (§6): `dense_id!` for every id of §6, `InstanceId`,
   `Names<I>` (sorted string ids → stable dense ids; `get`, `name`,
   `len`, `ids`), `Table<I, T>` (`get`, `find`, `iter`).
2. `content/pack.rs`: `Pack` with `#[serde(deny_unknown_fields)]` and
   every field optional (§11.1); the `Raw…` structs of the kinds in
   scope, using `Dec<T>` for every decimal and duration.
3. `content/expand.rs`: rows with `over: [materials]` expand `{m}`,
   `{m.<var>}` (the material's `vars` map) and `{M}` (its display text)
   in ids, fields and text keys, before resolution; an error names the
   template's file and line and the material.
4. `content/kinds/<kind>.rs` for each kind in scope: `resolve()` raw →
   built `…Def` of §6 (string refs → dense ids); `Tuning` `core` and
   `start` (§6 `CoreTuning`; `StartTuning`: starting skills, chars,
   bank, tools with QL, coins, given stations).
5. `content/mod.rs`: `Content` of §6 with the derived indexes
   (`actions_of_skill`, `items_with_tag`, `children`, `fingerprint`);
   `Content::build(&[ContentFile])` parses every file (via
   `shuyi_assets::parse_ron`, errors as `ContentError` with
   `line_of`), merges in sorted path order, expands, resolves, validates,
   collecting **every** problem.
6. `content/validate.rs`: checks 1–7 of §11.3 (parse, templates, ids,
   references, shapes incl. skill-tree and part cycles and curves,
   reachability as warnings on public stand-ins, text keys and the
   `deny` list + the title). Each kind's own checks are one call line
   here (append-only shared file, §3).
7. `content/fixtures.rs`: `fixtures::tiny() -> Arc<Content>` built in
   code: 2 skills, 6 items, 4 actions, 1 creature; rules tests never read
   files.
8. Game side: `content_files.rs` reads `content/**/*.ron` from the
   bundle (bytes → UTF-8, a bad file is a `ContentError`, paths through
   `bundle.display_path`); `stages::own` → `Own = Arc<Content>`;
   `text.rs` `Text` = UI keys from `ctx.text` + `Content.text`, `{game}`
   filled from `APP.name`.

Estimated size: about 1,900 changed lines.

## Acceptance criteria

- [x] `Content::build` reports every problem of a bad file set at once, each with file and line.
- [ ] ~~Template rows expand per material; ids and text keys follow §11.1's derived names.~~ Moved to ticket 0209 (the split).
- [x] Dense ids are stable for a given set of files (sorted string ids).
- [x] A text or id holding a `deny.ron` term or the title is refused.
- [x] `cargo shuyi check` lists content errors like any bad file.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (none).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: `Names`/`Table` lookups; expansion of `{m}`, `{m.var}`, `{M}`; each resolve.
- Content (`tests/content.rs`): one minimal bad file per error kind (unknown field, float, bad duration, duplicate id, unknown reference, cycle, unsorted curve, missing text key, deny term), each asserting file and line.
- Integration: `fixtures::tiny()` builds with no errors.

## Completion notes

**What was done**

- `ids.rs`: `From<u16>`/`Into<u16>` on every dense id; `Names<I>` (sorted
  string ids numbered by place: `get`, `name`, `len`, `ids`) and
  `Table<I, T>` (`get`, `find`, `iter`, `len`); `MAX_ROWS`.
- `content/mod.rs`: `Content` with every table of §6 (the kinds of 0209
  and later tickets as empty tables), `Renames`, the derived indexes
  (`children` now; `actions_of_skill` and `items_with_tag` filled by
  0209), `fingerprint` (the engine's FNV over every file's path and
  text), `warnings`; `Content::build` and `Content::build_with` with
  `BuildOptions { forbidden, strict, phase }`. Every problem of every file
  is collected, sorted by file and line.
- `content/load.rs`: each file parsed with `parse_ron_implicit_some`
  (an optional field is written as its value), rows merged by kind,
  sorted by id, ids checked (`[a-z0-9_]+`, one per kind, at most 65,535),
  text merged (a key twice is a problem).
- `content/scan.rs`: a token scan of a file's RON that finds each list
  field's rows and the line each starts on (strings, raw strings,
  nested block comments and attributes skipped), so a problem found after
  parsing names its row's line, and a reference's own line.
- `content/cx.rs`: the resolving context (`Origin`, `Row`, `AllNames`,
  one lookup per kind, every miss a problem with `SH2008`; modifiers).
- Kinds: characteristics (with `per_point` modifiers), groups, pages
  (layout, hosts, tabs), skills, materials, tuning `Core` (every
  `CoreTuning` field of §6, content writing all of them) and `Start`
  (skills, characteristics, coins, given stations, bank slots), projects
  and tracks by id, renames, text, the `deny` list. `ActionKind`,
  `DmgKind` and `Zone` (named by tabs and modifiers).
- `mods.rs`: the shape content writes a modifier in (`Sel`, `Target`,
  `Op`, `RawOp`, `Modifier`, `RawModifier`), `Add` read at the target's
  scale; the fold stays its ticket's.
- `content/validate.rs`: skill parent cycles (once per cycle), curves
  that must only rise or fall (`success`, `headroom`, `speed`, ...), pages
  that host no skill (a warning on the stand-ins, an error with private
  content), derived text keys, denied terms and the title in ids
  (as an id: lower case, `_`) and text (any case).
- `content/fixtures.rs`: `tiny()` is one RON file in code, built as the
  game builds its own.
- Game: `content_files.rs` (every `content/**/*.ron` of the bundle,
  shown paths, a non-UTF-8 file a `NotText` problem, the title from
  `APP.name` forbidden, strict when a content file is private),
  `stages::own` (`Own = Arc<Content>`), `text.rs` (`Text`: a UI key's
  text, else the content's, `{game}` filled from `APP.name`).
- Tests: `tests/content.rs` (19: one bad file per kind of problem, each
  asserting file and line: unknown field, float, bad duration, duplicate
  id, unknown reference, parent cycle, unsorted curve, a curve turning
  back, missing text key, text key twice, tuning part twice, deny term
  and title, renames; every problem at once; stable dense ids; tiny
  builds clean), unit tests in `ids.rs`, `mods.rs`, `scan.rs`, and the
  game's `content_files` and `text` tests. `cargo shuyi check` was run
  on a probe file with an unknown field: it listed
  `files/content/zz_probe.ron:2:51` (the probe was removed).

**Deviations**

- **Split (AGENTS.md rule 10):** the whole of T04 came to about 4,500
  changed lines. This PR keeps the loader, ids, the core kinds, the
  checks that need only them and the game side; ticket **0209** (filed
  here, `blocked_by: ["0203"]`) adds items, actions, improve, loot,
  creatures, prefixes, areas, shops, the material templates (`{m}`,
  `{m.var}`, `{M}`), reachability and the item/action text keys, and
  grows `tiny()` to 6 items, 4 actions and 1 creature. 0204 and 0301 now
  also wait on 0209.
- `ContentFile.path` is the path problems name (the bundle's shown
  path); the game passes files in path order and the rules keep it.
- `Content::build_with(files, &BuildOptions)` beside `build`: the rules
  never name the title, so the game passes it as a forbidden word, with
  whether the build has private content (`strict`).
- `Pack.deny` (any file may list denied terms; `deny.ron` is one).
- `RawProject` and `RawTrack` got an `id`, so stations and tracks can be
  named (the start's given stations); the rest of both stays their
  tickets'.
- `RawTuning::Core` holds a `Box<CoreTuning>`, `Start` a `RawStart`.
- `StartTuning.bank` and `.tools` come with the items (0209).
- `CoreTuning.offline_cap` is written as a duration (`"12h"`), kept in
  seconds.

**Engine gaps** (`engine-notes.md`)

- Rows of a data file have no ids or positions (proposal P7):
  `Names`/`Table`, `Cx` and the token scan of `scan.rs`.
- A game's own part can't report a warning and still load (new): the
  stand-ins' warnings stay in `Content::warnings`, which `check` doesn't
  list.

---
id: "0203"
title: Content schema core, loader and validation
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0202"]
nick_input: none
completed:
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

- [ ] `Content::build` reports every problem of a bad file set at once, each with file and line.
- [ ] Template rows expand per material; ids and text keys follow §11.1's derived names.
- [ ] Dense ids are stable for a given set of files (sorted string ids).
- [ ] A text or id holding a `deny.ron` term or the title is refused.
- [ ] `cargo shuyi check` lists content errors like any bad file.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (none).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: `Names`/`Table` lookups; expansion of `{m}`, `{m.var}`, `{M}`; each resolve.
- Content (`tests/content.rs`): one minimal bad file per error kind (unknown field, float, bad duration, duplicate id, unknown reference, cycle, unsorted curve, missing text key, deny term), each asserting file and line.
- Integration: `fixtures::tiny()` builds with no errors.

## Completion notes

*(Filled in by the session that completes the ticket.)*

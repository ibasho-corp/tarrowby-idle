---
id: "0209"
title: Content items, actions, creatures and material templates
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0203"]
nick_input: none
completed: 2026-12-19
---

# 0209 — Content items, actions, creatures and material templates

## Context

Split from ticket 0203 before its pull request: the whole of build plan
T04 came to about 4,500 changed lines, past the limit of about 3,000
(AGENTS.md rule 10). 0203 keeps the loader, ids, tables, the core kinds
(characteristics, groups, pages, skills, materials, tuning core and
start, projects and tracks by id, renames, text), the checks that need
only those, and the game side (`content_files.rs`, `text.rs`,
`Own = Arc<Content>`). This ticket adds the rest of
[`docs/architecture.md`](../../docs/architecture.md) §6 and §11 on top:
the kinds that name items, the material templates and reachability.

## Nick input

None.

## Scope

**In** (the rest of build plan T04):
- `content/kinds/{item,action,improve,loot,creature,area,shop}.rs`: each
  `Raw…` (decimals through `Dec<T>`) and built `…Def` of §6, with
  `resolve()`; items with their tool, equipment (weapon, armour) and
  food parts; actions (Gather/Make) with `RawReq`/`Req`, tool use,
  inputs (item or tag), outputs, extra loot; improve profiles (shape);
  loot tables; creatures and prefixes; areas; shops with offers.
- `Cx` lookups and names for items, tags, tool kinds, slots, actions,
  improve, loot, creatures, areas, prefixes, shops; `Cx::reqs`,
  `Cx::range`; `StartTuning.bank` and `.tools`; `RenameKind` `Item`,
  `Action`, `Creature`, `Area`; the indexes `actions_of_skill` and
  `items_with_tag`.
- `content/expand.rs`: rows with `over: [materials]` expanded in the
  file's text before parsing (`{m}`, `{m.<var>}` from the material's
  fields and `vars`, `{M}` its display text), copies written on the
  template's line so later lines keep their numbers, a problem in a copy
  naming its material; text keys `item.log_{m}` filled over the
  materials of the template whose id they name. Material `vars`.
- `validate.rs`: reachability (every input item or tag is given by an
  action, loot, a shop, a corpse or the start; every `Main` skill of the
  build's phase has an action), warnings on the stand-ins and errors on
  a private build; derived text keys `item.<id>`, `item.<id>.about`,
  `action.<id>`, `creature.<id>`, `area.<id>`.
- `fixtures::tiny()` grows to 2 skills, 6 items, 4 actions, 1 creature
  (with a prefix, an area, a shop and an improve profile).

**Out (do not do):**
- Real content files (0301); the systems that read these kinds (0204
  on).
- Effects and daily limits on actions (their systems add them).

Files touched: `crates/rules/src/content/**`, `crates/rules/tests/content.rs`.

## Implementation steps

1. Each kind file of the list above: raw shape with
   `#[serde(deny_unknown_fields)]`, built row, `resolve(raw, at, cx)`;
   per-row shape checks there (`min_time <= time`, `count.0 <= count.1`,
   a `Make` has inputs, loot weights not all zero, an area has a foe).
2. `load.rs`: the new kinds in `row_kinds!` (items, actions and loot take
   `over`; a copy's material goes on its `Origin`); tags, tool kinds and
   slots named by items; a first pass reading every file's materials and
   text for the templates; `read` expands each file first and maps a
   parse error's column to its copy's material.
3. `expand.rs` on top of `scan.rs` (0203's token scan of a file's rows).
4. `validate.rs`: `reachable` grows; `text_keys` lists the new kinds.
5. `fixtures.rs` and `tests/content.rs`.

Estimated size: about 1,900 changed lines (code, tests, this file).

## Acceptance criteria

- [x] Template rows expand per material; ids and text keys follow §11.1's derived names.
- [x] A problem in a template's copy names the template's file and line and the material.
- [x] Reachability warns on the stand-ins and refuses a private build.
- [x] `fixtures::tiny()` builds with no errors: 2 skills, 6 items, 4 actions, 1 creature.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (none).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: expansion of `{m}`, `{m.var}`, `{M}`; rows keep their lines; a missing material or var named; each new kind's resolve.
- Content (`tests/content.rs`): a bad duration on a creature, an unknown item reference, an action's shapes, a template problem with its material, reachability warnings and strict errors, item renames.
- Integration: `fixtures::tiny()` builds with no errors.

## Completion notes

**What was done**

- Kinds with their raw shape, built row and `resolve`: items (tool,
  equipment with weapon and armour, food; tags, material, improve
  profile and skill, corpse of, keeps rarity of), actions (`ActionKind`,
  `RawReq`/`Req`, `Need`, tool use, item or tag inputs, outputs with
  counts and chance, extra loot, source cap, quality spread, stamina,
  hunger, gain), improve profiles (tool and material steps, margin),
  loot tables, creatures and prefixes, areas, shops (items, bank slots,
  upgrades). Per-row checks in each `resolve`: `min_time <= time`, a
  `Make` with no inputs, ranges that fall, loot whose weights are all 0,
  an area with no foe that can come.
- `Cx`: names and lookups for items, tags (each on an item), tool kinds
  (each some item's), slots, actions, improve, loot, creatures, areas,
  prefixes, shops; `reqs`, `range`. `StartTuning.bank` and `.tools`;
  `RenameKind` `Item`, `Action`, `Creature`, `Area`; the indexes
  `actions_of_skill` and `items_with_tag`.
- `expand.rs` (on 0203's `scan.rs`): template rows expanded in the
  file's text before parsing, `{m}`, `{m.<var>}` (the material's fields
  as written and its `vars`) and `{M}` (its `material.<id>` text) filled
  in strings, copies on the template's first line (later lines keep
  their numbers), an unknown material or var named at the template's
  line, a parse problem in a copy naming its material by column; text
  keys naming a template's id (`item.log_{m}.about`) filled over its
  materials. A first pass reads every file's materials and text for
  this. Material `vars`.
- `validate.rs`: reachability (inputs given by an action, loot, a shop,
  a corpse or the start; `Main` skills of the build's phase with an
  action), warnings on the stand-ins, errors with private content; the
  derived keys `item.<id>`, `item.<id>.about`, `action.<id>`,
  `creature.<id>`, `area.<id>`.
- `fixtures::tiny()`: 2 skills, 6 items (two templates over birch and
  oak, a hatchet, a saw), 4 actions (two templates), 1 creature with a
  prefix, an area, a shop, an improve profile, the start's tools.
- Tests: `tests/content.rs` grows to 26 (templates per material, a
  template problem with its line and material, reachability warnings
  and strict errors, action shapes, a creature's bad duration, an
  unknown item, item renames, every new kind's resolve); unit tests of
  `fill`, row expansion keeping lines, a missing material or var.

**Deviations**

- Templates expand in the file's text, not on a parsed value: a filled
  number is then read as any other (`difficulty: "{m.difficulty}"`), and
  RON's own errors keep their line. A file with a template problem is
  not parsed (its rows would only repeat the problem).
- Items, actions and loot take `over`; another kind writing it gets
  RON's unknown-field problem.
- A template's text key matches a template by its id segment
  (`item.<id>[.about]`), not by a substring.
- Actions' effects and daily limits are left to their systems' tickets.

**Engine gaps** (`engine-notes.md`)

- No row templates in data files (part of proposal P7): `expand.rs`.

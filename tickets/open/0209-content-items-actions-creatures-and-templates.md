---
id: "0209"
title: Content items, actions, creatures and material templates
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0203"]
nick_input: none
completed:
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

- [ ] Template rows expand per material; ids and text keys follow §11.1's derived names.
- [ ] A problem in a template's copy names the template's file and line and the material.
- [ ] Reachability warns on the stand-ins and refuses a private build.
- [ ] `fixtures::tiny()` builds with no errors: 2 skills, 6 items, 4 actions, 1 creature.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (none).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: expansion of `{m}`, `{m.var}`, `{M}`; rows keep their lines; a missing material or var named; each new kind's resolve.
- Content (`tests/content.rs`): a bad duration on a creature, an unknown item reference, an action's shapes, a template problem with its material, reachability warnings and strict errors, item renames.
- Integration: `fixtures::tiny()` builds with no errors.

## Completion notes

*(Filled in by the session that completes the ticket.)*

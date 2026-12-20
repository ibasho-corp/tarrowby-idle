---
id: "0301"
title: Roster tree and slice stand-ins (data only)
type: content
milestone: M1 Vertical slice
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: ["0203", "0209", "0401"]
nick_input: none
completed:
---

# 0301 — Roster tree and slice stand-ins (data only)

## Context

Every skill id ships from the first build so saves stay safe; `phase`
gates actions, never ids ([`docs/design/roster.md`](../../docs/design/roster.md)
§1, §3, §4.1; [`docs/architecture.md`](../../docs/architecture.md) §11).
The public repository holds **stand-ins with invented numbers**; the
private repository will replace them with tables written from Wurmpedia
and player sheets (M2, ADR-0002). This ticket writes the whole roster tree
and the slice's stand-in content: woodcutting, mining, carpentry,
smithing and one combat area.

`blocked_by` names 0401 too: this ticket appends to
`files/skin/glyphs.ron`, which 0401 creates.

## Nick input

None. Names follow roster.md (proposed, Nick to confirm through
[`docs/design/skills.md`](../../docs/design/skills.md)).

## Scope

**In** (build plan T05): `tree/{chars,groups,pages,skills}.ron` with
**all 139 roster ids, 30 pages, 8 groups** (from the roster);
`materials.ron`; items, actions and text for the slice: woodcutting (3
trees), mining (rock, iron, copper, tin), carpentry (planks, shafts,
handles, a crate), smithing (smelt 3 metals, nails, 4 tool heads,
assemble 4 tools), the forge, anvil and campfire given by
`tuning/start.ron`; `creatures/woodland.ron`, `loot/woodland.ron` (rat,
boar, black wolf, brown bear); one shop; `tuning/core.ron`; `deny.ron`;
glyphs for every icon id.

**Out (do not do):**
- Any Rust. Any text, number or table copied from Wurmpedia or a player
  sheet (stand-ins are invented; real data is private, M2).
- Foraging, firemaking and cooking actions (roster's slice list; the
  build plan's M1 slice is the four pages above plus combat).

Files touched: `crates/game/files/content/**`,
`crates/game/files/skin/glyphs.ron` (append).

## Implementation steps

1. `tree/chars.ron`: the 7 characteristics and 3 groups of roster §2
   with our labels (Might, Endurance, Finesse, Reason, Quickness,
   Resolve, Attunement; Brawn, Wits, Spirit) and `per_point` modifiers as
   in architecture §11.2.
2. `tree/groups.ron`, `tree/pages.ron`: 8 groups, 30 pages with layout,
   hosts, tabs, icon and sort (roster §3, architecture §13.9).
3. `tree/skills.ron`: every roster id with kind, parent and
   `parent_share`, chars shares, page, icon, phase.
4. `materials.ron`: 3 woods, rock, iron, copper, tin (and the `vars` the
   templates use, e.g. `tier_req`).
5. `items/*.ron`, `actions/{woodcutting,mining,carpentry,smithing}.ron`,
   `improve.ron` (shapes only), `shops.ron` (one
   trader), `creatures/woodland.ron`, `loot/woodland.ron` (four
   creatures, one area `woodland_edge`, two prefixes).
6. `tuning/core.ron` (every `CoreTuning` field with invented stand-in
   curves), `tuning/start.ron` (starting skills, chars, a few tools,
   coins, the given forge, anvil and campfire), `tuning/combat.ron`
   (death per 0005's default).
7. `deny.ron`: the source MMO's proper nouns the research lists
   (deities, kingdoms, servers, moon metals, uniques, spells, paths) and
   its name.
8. `text/en/*.ron`: every derived text key (§11.1) in our own words;
   `skin/glyphs.ron`: a glyph and palette role for every icon id.

Estimated size: about 1,600 changed lines (RON).

## Acceptance criteria

- [ ] The public content builds with no errors (`cargo shuyi check`, `game/tests/content_loads.rs` once it exists); reachability warnings only for later phases.
- [ ] All 139 roster ids, 30 pages and 8 groups are present.
- [ ] The slice chain works on data alone: fell → saw planks / carve shafts; mine → smelt → smith heads → assemble tools.
- [ ] No text or id holds a `deny.ron` term or the title.
- [ ] Every icon id has a glyph.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (stand-in content only).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Content: the existing `Content::build` tests over the public files.

## Completion notes

*(Filled in by the session that completes the ticket.)*

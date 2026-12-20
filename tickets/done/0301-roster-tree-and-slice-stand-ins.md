---
id: "0301"
title: Roster tree and slice stand-ins (data only)
type: content
milestone: M1 Vertical slice
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: done
blocked_by: ["0203", "0209", "0401"]
nick_input: none
completed: 2026-12-19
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

- [x] The public content builds with no errors (`cargo shuyi check`, `game/tests/content_loads.rs` once it exists); reachability warnings only for later phases.
- [x] All 139 roster ids, 30 pages and 8 groups are present.
- [x] The slice chain works on data alone: fell → saw planks / carve shafts; mine → smelt → smith heads → assemble tools.
- [x] No text or id holds a `deny.ron` term or the title.
- [x] Every icon id has a glyph.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (stand-in content only).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Content: the existing `Content::build` tests over the public files.

## Completion notes

**What was done**

- `content/tree/`: `chars.ron` (the 7 characteristics in 3 sets, Brawn,
  Wits and Spirit, with architecture §11.2's `per_point` modifiers),
  `groups.ron` (8 groups), `pages.ron` (30 pages: layout, hosts, tabs with
  their skills, kinds and sub-groups, icon, sort), `skills.ron` (all 129
  skills: kind, parent with a 20% share, characteristic shares, page,
  icon, phase). With the 7 characteristics and their 3 sets, that is the
  roster's 139 ids. Generated once from `roster.json` by a script kept
  outside the repository; the files are the source from now on.
- The slice's stand-ins (invented numbers): `materials.ron` (birch, pine,
  oak, rock, iron, tin, copper, with `tier_req` and work-time `vars`);
  `items/{wood,metal,tools,beast}.ron` (logs and planks per wood, shafts,
  handles, a small crate; rock shards, ore and lumps per metal, nails,
  four tool heads; hatchet, pickaxe, hammer, carving knife, saw,
  whetstone, file, mallet, bucket of water; meat, bone, pelt, tusk, bear
  claw); `actions/{woodcutting,mining,carpentry,smithing}.ron` (fell 3
  woods; mine rock and 3 metals; saw planks, carve shafts and handles,
  make a crate, improve wood; smelt 3 metals, forge nails and 4 heads,
  fit 4 tools, improve metal); `improve.ron` (metal and wood profiles,
  shapes only); `projects.ron` (forge, anvil, campfire, ids only);
  `shops.ron` (the trader); `creatures/woodland.ron` (large rat, wild
  boar, black wolf, brown bear; area `woodland_edge`; prefixes hardy and
  sickly); `loot/woodland.ron`; `tuning/core.ron` (every `CoreTuning`
  field); `tuning/start.ron` (skills, the five tools, logs, coins, bank
  slots, the given forge, anvil and campfire); `deny.ron`.
- `text/en/tree.ron` and `text/en/slice.ron`: every derived key, plus
  `char_group.<id>`, `tab.<page>.<tab>`, `tab_group.smithing.<group>`,
  `prefix.<id>` and `shop.trader` for the pages to come.
- `skin/glyphs.ron`: a glyph and ink for every icon id the content names
  (199; a script checked none is missing and each glyph is in the atlas).
- The chain on data alone: fell → saw planks / carve shafts and handles;
  mine → smelt (logs as fuel) → forge nails and heads → fit tools; nails
  and planks → crate. The public build has no warning: every phase-0
  `Main` skill (woodcutting, mining, carpentry, smithing, blacksmithing)
  has actions and every input is given by an action, a drop, the shop or
  the start.

**Deviations**

- Characteristic ids are our labels (`might`, `endurance`, ...; sets
  `brawn`, `wits`, `spirit`), as architecture §11.2 and the rules'
  fixture write them, not `roster.json`'s `body_strength` and so on.
  The three sets are the `group` labels of `chars.ron` (with
  `char_group.<id>` text), not rows: no kind holds them.
- `tuning/combat.ron` is not written: `CombatTuning` has no field yet
  (ticket 0208 adds death and the rest, and its file with them).
- Four tool heads and tools are hatchet, pickaxe, hammer and carving
  knife; the saw is the start's and the trader's.
- Icon ids are `<kind>.<id>` (`skill.mining`, `item.log`), as the
  glyph file's existing `page.bank` rows, not `page_woodcutting`.
- The deny list leaves out terms our own words contain, because
  `validate::deny` matches anywhere in an id or text: the deity "Fo"
  (foraging, forestry), "imp" (improve), "rune" (prune), "lore",
  "deed", and everyday words the source also uses. Whole-word matching
  for short terms needs a rules change (a follow-up ticket; not filed
  here to keep this PR data only).
- No test checks every content icon against the glyph skin yet
  (architecture §11.3 #8 gives that check to the game); a script checked
  it for this PR. It belongs with the first page that draws content
  icons.

**The agent's starting rules** (the design docs were silent)

- Phases: 0 is M1's slice as built; 1 the rest of the roster's slice
  (foraging, firemaking, cooking, hot food cooking: their actions are
  out of this ticket, first in M2); 2-4 the roster's p2-p4.
- Kinds: gathering, production, improve and religion skills are `Main`;
  combat skills and weapon groups (knives included) `Combat`; tool skills
  (hatchet, carving and butchering knife, hammer, pickaxe, saw, shovel,
  rake, scythe, sickle, stone chisel) `Tool`; the roster's passive skills
  and the parents that only gain from children (nature, cooking, tools)
  `Passive`; healing, first aid and the thievery skills `Main`.
- Each skill gives its main characteristic 2% of its gain and each other
  linked one 1%; each child gives its parent 20%; lockpicking's failures
  give nothing (architecture's example).
- Stand-in numbers throughout (difficulties, times, gains, yields,
  prices, creature stats, loot weights, curves) are invented for the
  bots to tune.

**GDD:** no change: stand-in content inside the roster's design
(`docs/design/roster.md`); the private checkout has no `docs/gdd/` yet.

**Engine gaps:** none.

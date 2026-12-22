# Quality

Status: Proposed by the agent, 2026-12-19; Nick to confirm

## Nick's words

(None yet. This file is an agent proposal.)

## Summary

Every item has a **quality level (QL) from 0 to 100**, shown with 2
decimals in lists and 4 in the item's detail (`QL 71.38`, `71.3812`). QL is
the game's main "loot" axis (pillar 1). It decides how well a tool works,
how hard a weapon hits, how much a meal nourishes and what the Trader pays.

- **Gathered** things get their QL from your skill, your tool and the node
  (each node has a QL cap).
- **Made** things get their QL from your skill, your tool and the QL of the
  inputs, and **start below their potential** on purpose.
- **Improving** raises an item's QL one step at a time with the right tools
  and materials. It is its own activity.
- Stackable materials keep **one stack with an averaged QL**.
- Tools and gear take **damage** with use and are **repaired**; at 100
  damage they break.
- Now and then work comes out **rare, supreme or fantastic**.

## 1. What QL does

| Item | What higher QL gives [tune] |
|---|---|
| Tool | Faster actions (up to −30% time at QL 100), higher effective skill (up to +10), better QL of what it makes, slower wear |
| Weapon | More damage (×0.5 at QL 0 to ×1.5 at QL 100), slower wear |
| Armour | More damage reduction, slower wear |
| Food | More Nourishment and fullness, longer Knacks |
| Station (forge, oven, loom...) | Bigger station bonus (speed, QL cap), longer fuel |
| Material | Higher QL of what is made from it; needed to improve high-QL items |
| Anything | Sale value (see `economy.md`) |

**Effective QL**: damage lowers it. `effective QL = QL × (100 − damage) / 100`
(Wurmpedia's rule). For weapons, armour and shields we also use Wurmpedia's
low-QL lift, so a cheap weapon is still usable:

| Actual QL | 1 | 10 | 20 | 30 | 40 | 50 | 60 | 70+ |
|---|---|---|---|---|---|---|---|---|
| Counts as | 20 | 34.7 | 43.6 | 50.4 | 56.1 | 61.2 | 65.8 | same |

## 2. QL of gathered things

```
target = lower of (node's QL cap, what your effective skill allows)
         + rarity bonus of the tool
result = somewhere between 60% and 100% of target (seeded roll),
         the low end rising with Familiarity
```

- **Nodes have caps**: a young birch caps at 20, a mature one at 40, an old
  one at 60, a very old one at 80 [verify Wurm's tree ages]. Ore veins roll a
  cap when found: *poor* 10-30, *common* 25-50, *rich* 50-80, *mother lode*
  80-99. **Prospecting** reveals a vein's cap and size before you commit.
- Veins hold a quantity (e.g. 2,000-8,000 ore [tune]). When one runs dry, a
  new vein of that ore is found with a fresh cap roll, so prospecting for a
  rich vein is a small recurring goal.
- Effective skill sets the other limit: at Mining 30 you can't pull QL 80
  ore out of a mother lode yet.

## 3. QL of made things

```
target = lower of (what your effective skill allows,
                   weighted average QL of the inputs + tool bonus)
result = 60%-100% of target, the low end rising with Familiarity
```

- Inputs matter: smithing a blade from QL 30 lumps caps it near 30 even at
  high skill.
- New items **start low** (often half their potential) so the improve loop
  has room to work. This is Wurm's rhythm: make it, then improve it.

## 4. Stacks and averaged QL

- Stackable things (ore, lumps, logs, planks, grain, meat, cloth, herbs...)
  sit in **one bank stack per item**, with an **exact average QL**. Putting
  10 logs of QL 30 into a stack of 30 logs of QL 50 gives 40 logs of QL 45.
  (Wurm averages combined materials by weight.)
- Taking from a stack takes the average.
- **Split stack** (an option on any stackable): choose a QL line, say 40.
  Units at or above it go to a second stack, so you can keep good lumps for
  improving while cheap ones feed bulk work. One split per item, so the bank
  never explodes into one slot per QL.
- Rare, supreme and fantastic materials keep their **own stacks**.
- Tools, weapons, armour, jewelry and other gear are **single items**, each
  with its own QL, damage, rarity, enchants and maker's mark.

## 5. Improving

Improving is Wurm's heart and our biggest difference from Melvor. Each
crafting page has an **Improve** tab (unlocked at 5 in that skill).

**The loop:**

1. Pick an item (or "every hatchet below QL 40").
2. The item shows its **next required step**: a tool to use (hammer,
   whetstone, pelt, water...) or a material to work in (a lump, a log, a
   scrap of cloth).
3. The action runs. A tool step needs the tool owned (it wears a little). A
   material step uses **1 unit** from a stack whose QL is at least
   **item QL − 10**.
4. **Success** raises QL by a step that shrinks as the item nears your
   limit:
   `QL gain = step × (limit − QL) ÷ limit`, where the limit comes from your
   effective skill and your tools.
   Then a new required step is drawn.
5. **Failure** adds a little damage; a **bad failure** (about 1 in 10
   failures [tune]) also loses some QL.
6. It repeats until the target QL ("Improve until QL 50") or until it stops
   gaining.

**Improve steps by material** (from Wurmpedia where it has them):

| Material | Steps |
|---|---|
| Metal (needs the forge hot) | hammer, whetstone, pelt, water, a lump of the same metal |
| Wood | carving knife, file, mallet, a log |
| Cloth | needle, scissors, string of cloth, water |
| Leather | awl, leather knife, needle, a piece of leather, water [verify] |
| Stone | stone chisel, a rock shard [verify] |
| Clay | hands, water, clay [verify] |

**The sweet spot**: skill gain is best when the item's QL is at least
`0.65 × skill + 30` (our own numbers, ticket 0509). At skill 40 that is QL
56. Improving at the
sweet spot doubles gain. The Improve tab marks items in the sweet spot, so
players learn "improve things near my level for skill, push to the limit for
value".

**Priests can't improve** (Wurm's rule, our default D03): see `spirit.md`.

## 6. Damage and repair

- Each use adds **damage** to the tool or worn gear (0.01-0.05 per action
  for tools [tune], per hit taken for armour). Higher QL wears more slowly.
- Damage lowers effective QL (above). At **100** the item breaks and is gone;
  the toast says so, and the action switches to another tool of that kind if
  you own one, else stops.
- **Repair** (Tools page, Repairing skill): a free, timed action that removes
  damage. Each repair also takes **0.01 QL** [tune], a tiny sink so QL never
  only goes up.
- A **Repair queue** setting: "repair anything above 30 damage between
  actions" keeps idle play safe.

## 7. Rarity: rare, supreme, fantastic

*Supreme* and *fantastic* are the ids in the data. The player reads **Rare,
Masterwork, Fabled** (`naming.md` §2).

Our name for Wurm's "moment of inspiration" is a **Spark**.

- A Spark **opens about once every 3 hours of active work** [tune], at
  seeded random times, and stays open **15 seconds**. Only working time
  counts, so fast actions can't farm it. (Wurm's hint is about "a 50% chance
  each hour"; we space it out because an idle game works ~16 hours a day.)
- While a Spark is open, the next completion that can be rare rolls:
  **rare** most of the time, **supreme** 1 in 30 of those, **fantastic** 1
  in 30 of those [tune]. At ~16 working hours a day that is **a handful of
  rares a day, about one supreme a week, and a fantastic every half year or
  so**: fantastic is a legend.
- The header shows a small Spark marker while one is open.

| Rarity | Frame | Tool bonus to produced QL [tune] | Other effects | Skill gain on that attempt | Sale value |
|---|---|---|---|---|---|
| Rare | silver | +1.5 | +5% speed; food +10% Nourishment and Knack time | ×2 | ×2 |
| Supreme | gold | +3 | +10% speed; food +40% | ×5 | ×5 |
| Fantastic | ember | +6 | +15% speed; food +90% | ×50 | ×20 |

- Tool bonuses shrink above QL 90 (Wurmpedia). Food numbers are Wurmpedia's.
- A rare **head or blade** makes the finished tool rare. A rare **material**
  has a 1 in 100 chance to pass its rarity to an item it improves.

## 8. Stations

Stations (campfire, forge, oven, kiln, loom, spinning wheel, bed, altar...)
are built as **projects** on the Homestead page: a checklist of parts, each
part an action in some skill. A station's QL is the average of its parts and
scales its bonus. The slice starts with a campfire, a forge and anvil and a
cooking pot already built.

Proposed station bonuses [tune]:

| Station | Bonus |
|---|---|
| Forge | needed to smelt and to smith; −10% smithing time at QL 50, −20% at 100; hot for 20 min per log (more with charcoal) |
| Oven | needed to bake; +QL cap for baked food |
| Loom, spinning wheel | needed for cloth |
| Bed | allows Rested to build while away (see `actions-and-time.md`); bed QL raises the rate |
| Altar | +prayer success, a faith bonus for your deity |
| Storage shed, larder | +bank slots, food storage |

## Where this came from

Wurmpedia *Quality level* (effective QL, the low-QL table, what QL affects),
*Improving* and *Smithing* (improve tools, sweet spot `0.65 × skill + 30`,
lumps within about 20 QL), *Rarity*, *Cooking* (rare food +10/+40/+90%).
Numbers not from those pages are ours.

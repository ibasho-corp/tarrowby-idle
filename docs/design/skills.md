# Skills

Status: Proposed by the agent, 2026-12-19; Nick to confirm

## Nick's words

> "p much I want all of the skils etc except in an incremental / idle game"

(Nothing below is decided yet.)

## Summary

- **129 skills** (every Wurm Online skill) plus **7 characteristics**, all
  present from the first build. Each skill is a **decimal from 0 to 100**,
  shown like `43.271654`. There are no XP points and no 1-99 levels.
- Skills rise a little on **every attempt**, most when the attempt is about
  a **50% coin flip**, and more slowly the higher the skill is.
- New actions **unlock at whole numbers** ("Needs Blacksmithing 20"), so
  crossing a whole number is the "level up" moment.
- Skills sit in a **tree**: children feed their parent, the parent helps its
  children. **Tool skills** rise whenever a tool is used.
- **Characteristics** (our names for Wurm's body, mind and soul stats) rise
  far more slowly from every linked skill and act as small global bonuses.

## 1. The 0-100 decimal skill

| What | Rule |
|---|---|
| Range | 0.000000 to 100.000000 (6 decimals, like Wurm) |
| Starting value | 1.000000 for every skill [verify Wurm's start values]; characteristics 10 (ours, not the source's; ticket 0512) |
| How it is shown | Sidebar: the whole number large, 2 decimals small (`43.27`). Skill page header and gain pop-ups: all 6 decimals (`43.271654`, `+0.012345`) |
| Unlocks | Always on a whole number: "Needs Mining 20" means 20.000000 or more |
| Cap | 100.000000. 99 to 100 is a very long goal, as in Wurm |
| Loss | Skills never go down (Wurm can take a little skill on death [verify]; we don't) |

Why decimals instead of Melvor's 1-99 levels: it is Wurm's own model, it
makes the game look and feel different from Melvor at a glance, and it means
there is always visible progress, even at 95.

## 2. How a skill rises

Each attempt at an action (success or not) gives a small **gain**:

```
gain = base gain of the action
     × attempt length          (a 10 s action gives twice what a 5 s one does)
     × chance factor           (best at a 50% success chance; see below)
     × headroom                (shrinks as the skill nears 100)
     × success or failure      (a failure gives half by default; some skills none)
     × bonuses                 (Rested ×1.5, Talents +10% each, Nourishment up to +5%,
                                tired ×0.5, rare work ×2/×5/×50 ...)
capped at +1.000000 per attempt
```

### The chance factor: the sweet spot

| Success chance | Chance factor |
|---|---|
| 5% or 95% | ×0.2 |
| 25% or 75% | ×0.6 |
| 50% | ×1.0 (the best) |

This comes straight from Wurm (gain peaks near a 50% chance). It means the
newest unlocked action is **not always the best one to train on**. Each
action card shows a **gain rating of 1 to 5 pips** combining the chance
factor and headroom, so the player can see where the sweet spot is without
doing maths.

Because gain is linear in attempt length, a faster tool does not raise skill
per hour; it raises **items per hour**. Every card shows both.

### Failures

By default a failed attempt gives **half** the gain. Some skills gain
**nothing** on failure (Wurm: lockpicking and a few others): Lockpicking,
Stealing, Taming [verify list]. A failure in crafting may use up part of the
inputs (see `actions-and-time.md`).

### Pace targets (the tuning goal)

The headroom curve is the main knob. Nick confirms the **targets**; the
balance bots tune the curve to hit them.

Hours below = time training **one skill** on its best action, with an
average tool for the level, average food, no Rested, no Talents. A player who
checks in twice a day with the 12-hour offline cap gets about **16 simulated
hours a day**.

| From → to | Hours for this step | Total hours | Feels like (at ~16 h/day) |
|---|---|---|---|
| 1 → 10 | 0.5 | 0.5 | the first session |
| 10 → 20 | 1.5 | 2 | the first evening |
| 20 → 30 | 3 | 5 | the first day |
| 30 → 50 | 15 | 20 | days 2-3 |
| 50 → 70 | 35 | 55 | the first week |
| 70 → 90 | 200 | ~255 | about a month |
| 90 → 99 | 550 | ~800 | two to three months |
| 99 → 100 | 400 | ~1,200 | a long-term trophy |

All [tune]. Rested takes a third off the real time for whatever it covers; parents also
rise from their children, so a parent like Smithing reaches 50 without ever
being trained directly.

For comparison: a Melvor skill from 1 to 99 takes very roughly 100-250
hours of play. One of our skills to 99 is slower (~800 h), but we have
~130 of them, most rise passively alongside others, and the steps that
matter early (to 30 and 50) are fast.

### Optional: the novice curve (D08)

Wurm's "epic curve" (`effective = 2x − x²/100`) doubles low skills. We could
apply it to *effective* skill below 20 as an easy start. **Default: off.**

## 3. Effective skill: what an action actually checks

An action checks its skill's **effective** value, which is the skill plus
helpers:

| Helper | Proposed size |
|---|---|
| Parent skill | + parent ÷ 10 (Smithing 30 gives Blacksmithing +3) |
| Tool skill | + tool skill ÷ 10 (Hammer 20 gives +2) |
| Tool quality | from +0 (QL 0) to about +10 (QL 100), after damage [tune] |
| Linked characteristic | 0 at 20, about +2 at 50, about +5 at 100 [tune] |
| Familiarity with this action | up to +2 at Familiarity 100 |
| Rarity, enchants, stations | small, each shown in the breakdown |

The breakdown tooltip lists each line, so "why is my chance 62%?" always has
an answer.

## 4. Unlocks

Unlocks are whole-number thresholds in a skill. Locked actions stay
**visible and greyed** with their requirement, so the next goal is always on
screen.

Proposed ladder shape for every skill:

- A new action, node or recipe **every 5 points up to 50**, then **every
  10 points** to 90. A few late unlocks at 90-99.
- Other things that unlock on a skill threshold: a **tab** on a page (e.g.
  the Improve tab at 5 in a crafting skill), a **fight mode** (Defensive at
  weapon skill 50), a **project** (a bed at Fine carpentry 20), an
  **enchant** (by Channeling), a **meditation path level**.

Example ladders [tune; tree and ore difficulties are [verify]]:

| Woodcutting | Needs | Mining | Needs | Blacksmithing | Needs |
|---|---|---|---|---|---|
| Birch (young, mature) | 1 | Rock (shards) | 1 | Iron nails | 1 |
| Pine | 5 | Iron ore | 3 | Iron ribbon | 3 |
| Linden | 10 | Copper ore | 10 | Pickaxe blade | 5 |
| Old trees of any species | +15 over the species | Tin ore | 15 | Hammer head | 8 |
| Oak | 20 | Sandstone | 15 | Saw blade | 10 |
| Cedar | 30 | Marble | 20 | Shovel blade | 12 |
| Maple | 40 | Zinc ore | 25 | Hatchet head | 15 |
| Chestnut | 50 | Lead ore | 30 | Frying pan | 20 |
| Walnut | 60 | Rock salt | 35 | Needle | 25 |
| Very old trees | +30 over the species | Silver ore | 40 | Lock and key parts | 30 |
| | | Gold ore | 50 | Anvil (a project) | 40 |
| | | The three star metals (ours) | 70 / 80 / 90 | Large anvil | 60 |

## 5. The skill tree

Every skill has at most one parent. A child's gain also gives its parent
**20%** of that gain [tune] (tool and gear bonuses don't count toward the
parent, as in Wurm). The parent then helps every child through effective
skill (+ parent ÷ 10).

Main families (full list in the roster):

| Parent | Children |
|---|---|
| Carpentry | Fine carpentry, Toy making, Ship building, Bowyery, Fletching |
| Smithing | Blacksmithing, Metallurgy, Weapon smithing (→ Blades, Weapon heads), Armour smithing (→ Chain, Plate, Shield smithing), Jewelry smithing, Locksmithing |
| Tailoring | Cloth tailoring, Leatherworking |
| Masonry | Stone cutting |
| Cooking | Hot food cooking, Baking, Beverages, Dairy, Butchering |
| Nature | Farming, Gardening, Forestry, Foraging, Botanizing, Fishing, Animal husbandry, Milking, Animal taming, Papyrusmaking, Meditation |
| Alchemy | Natural substances |
| Healing | First aid |
| Religion | Prayer, Channeling, Exorcism, Preaching |
| Fighting | Aggressive, Normal and Defensive fighting, Weaponless fighting, Shield bashing, Taunting |
| Weapon groups | Axes, Swords, Mauls, Clubs, Hammers, Polearms, Knives, Shields (each with its weapons) |
| Archery | Short bow, Reflex bow, Long bow |
| Thievery | Lockpicking, Stealing, Traps |
| War machines | Catapults, Trebuchet, Ballista |
| Toys | Yoyo, Puppeteering |
| Tools | Hammer, Pickaxe, Saw, Shovel, Rake, Scythe, Sickle, Stone chisel, Repairing |

Stand-alone skills (no parent): Woodcutting, Mining, Prospecting, Digging,
Firemaking, Coal-making, Paving, Pottery, Ropemaking, Thatching, Milling,
Archaeology (→ Restoration), Climbing, Tracking, Mapmaking.

## 6. Tool skills

Tool skills (Hammer, Saw, Pickaxe, Shovel, Rake, Scythe, Sickle, Stone
chisel, the knives, the weapon skills when a weapon is used as a tool) have
**no page of their own**. They:

- rise on every action that uses the tool (about **30%** of that action's
  gain [tune]),
- add tool skill ÷ 10 to that action's effective skill,
- are listed on the **Tools** page and in the tool's tooltip.

Example: felling a tree with a hatchet trains Woodcutting, Hatchet (and so
Axes) and the characteristics Might and Endurance.

## 7. Characteristics

Our own names for Wurm's seven body, mind and soul stats (the full Wurm set
is renamed, see `naming.md`):

| Ours | Group | What it does here (per point above 10) [tune] |
|---|---|---|
| **Might** | Brawn | +0.5% melee and archery damage; +1% carry per gathering trip; −0.3% damage taken |
| **Endurance** | Brawn | **+15 minutes on the time away that counts** (Nick, 2026-12-21: "probably inc offline idle limit"); maybe also faster healing and longer meals, open |
| **Finesse** | Craft | +0.1 defense in combat; +0.1% success on fine work (jewelry, fine carpentry, fletching) |
| **Reason** | Craft | +0.2% success chance on making and improving (62% becomes 64% at 10 points); +1 work-order slot at 15, 20, 30 and 40 |
| **Quickness** | Craft | −0.2% time on every action (−6% at 40); +0.3% swing speed |
| **Resolve** | Spirit | +0.5% enchant power; +0.3% prayer success; resistance to creature spells |
| **Attunement** | Spirit | +1% favor pool and favor regeneration; +0.2% rare-find chance when foraging and botanizing |

- The groups are ours (ticket 0223): Brawn is Might and Endurance, Craft is
  Finesse, Reason and Quickness, Spirit is Resolve and Attunement. A skill's
  help from its characteristic is 0 at 10, +2 at 40 and +5 at 100.
- All start at **10**, a number of our own (proposed; Nick to confirm, open
  question Q21). The group values (Brawn, Craft, Spirit) are the
  averages, shown but never trained.
- Each skill links to 1-3 characteristics (from Wurmpedia's table where it
  has the row, else our choice). Every gain gives its characteristics **1 to
  3%** of the gain, shrinking as the characteristic rises.
- Pace target [tune]: **15 in the first week**, **25 after two months**,
  **40 after about a year** of normal play. They never reset: they are the
  game's slow meta progression. We add no prestige loop.

## 8. Familiarity (per action)

Each action has its own **Familiarity** from 0 to 100 that rises by one
completion at a time, success or not. It is our answer to Melvor's
per-action mastery, but **never spent and never pooled**.

| Familiarity | Completions needed (total) | What it gives [tune] |
|---|---|---|
| 1 | 10 | |
| 10 | 250 | +0.2 effective skill, −1% time |
| 25 | 1,500 | +0.5, −2.5%, the produced-QL range narrows upward a little |
| 50 | 6,000 | +1, −5%, 5% chance to keep one input |
| 75 | 14,000 | +1.5, −7.5% |
| 100 | 25,000 | +2, −10%, 10% chance to keep one input, a gold edge on the card |

At ~5 s an attempt, Familiarity 100 is about 35 hours on one action.

## 9. Pages and groups (the sidebar)

Child skills are **tabs on their host page**, so 129 skills fit on **30
pages in 8 groups**. A page appears once one of its skills has an unlocked
action: about 9 rows at the start, 30 at the end.

| Group | Pages |
|---|---|
| Gathering | Woodcutting (+ Forestry), Mining (+ Prospecting), Digging, Fishing, Foraging (+ Botanizing), Archaeology (+ Restoration), Wayfaring (Climbing, Tracking, Mapmaking) |
| Refining | Firemaking (+ Coal-making), Masonry (+ Stone cutting, Paving), Pottery, Fibrecraft (Ropemaking, Papyrusmaking, Thatching) |
| Crafting | Carpentry (+ Fine carpentry, Ship building, Toy making), Bowcraft (Bowyery, Fletching), Smithing (+ 11 children), Tailoring (Cloth, Leather), Apothecary (Natural substances, First aid) |
| Kitchen | Cooking (Hot food, Baking, Beverages, Dairy, Milling), Butchery |
| Husbandry | Farming (+ Gardening), Ranch (Animal husbandry, Milking, Taming) |
| Combat | Combat (Fighting and its modes), Arms (31 weapon and shield skills), Archery, Thievery, Siege |
| Faith | Shrine (Religion, Prayer, Channeling, Exorcism, Preaching), Meditation |
| Character | Character (characteristics, the skill tree, Talents), Tools (tool skills, Repairing), Pastimes (Toys) |

Plus fixed rows: Bank, Shop, Homestead, Log, Almanac, Settings.

## 10. Release phases

All 139 ids ship in the first build (so saves never break); phases only
decide which **actions** exist.

| Phase | Active skills | Highlights |
|---|---|---|
| Slice | 8 (Woodcutting, Mining, Foraging, Firemaking, Carpentry, Blacksmithing, Hot food cooking, Fighting) | ~22 more rise passively (parents, tools, characteristics) |
| Homestead | +49 | stations as projects, farm, ranch, faith, meditation, cloth and leather |
| Breadth | +52 | armour, jewelry, bows, taming, priesthood, ships, exploration, thievery, every weapon |
| Extras | +8 | siege engines, toys |

## Where this came from

Wurmpedia *Skills*, *Characteristics*, *Affinity*, *Sleep bonus* (gain peaks
near 50%, gain is linear in action time, children feed parents without tool
bonuses, some skills gain nothing on failure, per-attempt cap) and the
roster in [`roster.md`](roster.md). Numbers are ours.

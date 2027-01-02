# Skills

Status: Proposed by the agent, 2026-12-19; Nick to confirm

## Nick's words

> "p much I want all of the skils etc except in an incremental / idle game"

> "ok so we prob cut SOME"

> "mostly agree, I kinda like paving, exorcism, and preacching, well, what can
> we turn these 3 into instead"

(Nick, 2026-12-22: the first of these two on the 129 skills, the second on the
list of cuts and merges below; then "Go ahead" to Roadbuilding, Ghost Hunting
and Storytelling. Ticket 0222.)

Decided with that: which skills are cut and merged, and the three new ones
(§5.1). The rest below is the agent's proposal.

## Summary

- **46 skills** (48 until ticket 0784, 129 until ticket 0222, 84 until 0390 to 0393, 78 until 0350 and 0355, 75 until 0673, 0675 and 0676, 69 until 0696, 68 until 0705 and 0714, 66 until 0716, 63 until 0715, 52 until 0737, 51 until 0748) plus **7 characteristics**, all
  present in every build. Each skill is a **decimal from 0 to 100**,
  shown like `43.271654`. There are no XP points and no 1-99 levels.
- Skills rise a little on **every attempt**, most when the attempt is about
  a **50% coin flip**, and more slowly the higher the skill is.
- New actions **unlock at whole numbers** ("Needs Blacksmithing 20"), so
  crossing a whole number is the "level up" moment.
- Skills sit in a **tree**: children feed their parent, the parent helps its
  children.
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
     × headroom                (shrinks as the skill nears 100, and is never nothing below it)
     × what is left to learn   (little from what is far below the skill; see below)
     × success or failure      (a failure gives half by default; some skills none)
     × bonuses                 (Rested ×1.5, Talents +10% each, Nourishment up to +10%,
                                rare work ×2/×5/×50 ...)
capped at +1.000000 per attempt, then
     × lessons                 (2% each, up to 20%, for the skill they were bought in: `economy.md` §6)
```

### The chance factor: the sweet spot

| Success chance | Chance factor |
|---|---|
| 5% or 95% | ×0.2 |
| 25% or 75% | ×0.6 |
| 50% | ×1.0 (the best) |

This comes straight from Wurm (gain peaks near a 50% chance). It means the
newest unlocked action is **not always the best one to train on**. Each
action card shows **Skill / hr**. It already counts the chance factor and the
headroom, so the best action to train on is the one with the highest number.

Because gain is linear in attempt length, a faster tool does not raise skill
per hour; it raises **items per hour**. Every card shows both.

### What is far below teaches little

Nick, 2026-12-24, on fighting: weak targets should teach to some level, then less
and less, down to barely anything. (Ticket 0620. The numbers are the agent's.)
It holds for everything that teaches, through one rule (`Lesson` in
`work/gain.rs`): a new kind of work or foe says how hard it is, and the rule does
the rest.

| Skill above it by | A foe teaches | Work teaches |
|---|---|---|
| 0 to 10 | all | all |
| 15 | 70% | all |
| 20 | 35% | all |
| 25 | 14% | all |
| 30 | 5% | all |
| 40 | 1% | 75% |
| 50 | 1% | 50% |
| 70 or more | 1% | 30% |

- **A foe** is measured by the level it is a match for: the middle of its attack
  and its defense. **Work** is measured by its difficulty.
- Work needs the milder one: success is near sure 40 levels past it, and the
  chance factor alone leaves a fifth. What this takes away is an early recipe
  that taught a master nearly as much as a late one (daub and stone blocks did). The
  later recipes of Masonry teach a tenth more since (ticket 0647), so it is learned about as fast as before.
- Work whose goods go into other work of the same skill teaches less, or the skill would
  rise twice for one thing: furniture (ticket 0673), the mill and drinks (0676), cut
  stone, three quarters of what it did as a skill of its own (0696), and bakes, seven
  tenths (0705).
- Every skill goes by **its own** level: a fighter of 60 with his first club
  learns clubs from rats, and no Fighting. A parent gets its share by its own
  level too, and so does the skill of a tool. The time told to the next level counts
  it.
- A vein found while mining teaches Prospecting by the ore's level (ticket 0623).
- What teaches at all never teaches nothing.
- A crop is the exception it was before: one long outgrown counts as a harder one,
  or good crop rotation would cost skill ([`farming.md`](farming.md)).

### Failures

By default a failed attempt gives **half** the gain. Some skills gain
**nothing** on failure (Wurm: lockpicking and a few others): Lockpicking,
Stealing, taming [verify list]. A failure in crafting may use up part of the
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
52 of them, most rise passively alongside others, and the steps that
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
| Practice with a hand tool | + 1 to 5% of the skill itself, in work with one of the nine hand tools of §6 (Mining 60 gives +3) [tune] |
| A weapon used as a tool | + its skill ÷ 10 (Axes 20 gives felling +2) |
| Tool quality | from +0 (QL 0) to about +10 (QL 100) [tune] |
| Linked characteristic | 0 at 10, +2 at 40, +5 at 100 [tune] |
| Familiarity with this action | up to +5 at Familiarity 100 |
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
  the Upgrade tab at 5 in a crafting skill), a **fighting style** (Defensive at
  Fighting 15), a **project** (a shed at Carpentry 14), an
  **enchant** (by Channeling), a **meditation path level**.

Example ladders [tune; tree and ore difficulties are [verify]]. What is in the
game is in bold, at its own level; the rest is proposed:

| Woodcutting | Needs | Mining | Needs | Blacksmithing | Needs |
|---|---|---|---|---|---|
| **Birch** | 1 | **Rock** (shards) | 1 | **Iron nails, hammer head** | 1 |
| **Pine** | 5 | **Iron ore** | 1 | **Knife blade** | 3 |
| Linden | 10 | **Tin ore** | 5 | **Saw blade** | 4 |
| **Oak** | 15 | **Copper ore** | 8 | **Hatchet head, file** | 5 |
| Old trees of any species | +15 over the species | Sandstone | 15 | **Sword blade, frying pan** | 6 |
| Cedar | 30 | Marble | 20 | **Sickle blade** | 7 |
| Maple | 40 | Zinc ore | 25 | **Pickaxe head** | 8 |
| Chestnut | 50 | Lead ore | 30 | **Shovel blade** | 10 |
| Walnut | 60 | Rock salt | 35 | **Fishing spear** | 12 |
| Very old trees | +30 over the species | Silver ore | 40 | **Cooking pot** | 14 |
| | | Gold ore | 50 | Anvil (a project) | 40 |
| | | The three star metals (ours) | 70 / 80 / 90 | Large anvil | 60 |

**A thing never opens before its parts** (ticket 0747). What work opens at is the highest level it
asks of any skill. By then everything it needs can be had: each part (of a kind, one that fits), its
tool, its station, and what those need in turn. Compared are:

- a part made in the same skill: by that skill's level;
- a part from another skill, a shop, a field or a fight: by the number of the level, so what takes a
  log felled at 15 asks for 15 of something. Work that opens a trade keeps its low level and asks for
  the other skill beside it ("Leatherworking 5, Woodcutting 15");
- what the character starts with is there at once. What only makes work better or faster (a jar, bait)
  isn't needed for it, luck (a casket) is no way to get a part, a corpse is cut up whatever left it,
  and upgrading a station opens with the station.

The same work in a better material opens no earlier. The content's check names each breach with both
levels (`content/opens.rs`), so a build with one fails.

**A craft is locked by crafts** (ticket 0771). A gathering skill says where a material can be had,
not whether one that was bought or found may be worked: oak is felled from Woodcutting 15 and sawn
from Carpentry 15, copper is mined from Mining 8 and smelted from Smithing 8. Some recipes
ask for a gathering skill still, mostly the first steps of a trade, which needs work at its first level;
they are listed with a reason in `crates/game/tests/ladders.rs`, which fails on a new one.

**Nor does it open far too late** (ticket 0763). Reckoned the same way, what is made opens at most 50
levels after the last of its parts (a secret dish 75), and no skill goes more than 12 levels with
nothing new of its own. The few that do are listed with a reason in `crates/game/tests/ladders.rs`,
which fails on a new one and on one that no longer needs its place.

**Leather and wood open a few things at a time** (ticket 0792). Above level 35, no more than two things of
Leatherworking, Tracking, Woodcutting, Forestry, Carpentry, Boatbuilding or Bowcraft open within 3
levels, places in a station or the grove counted. The same test file names what may pass it.

## 5. The skill tree

Every skill has at most one parent. A child's gain also gives its parent
**20%** of that gain [tune] (tool and gear bonuses don't count toward the
parent). The parent then helps every child through effective skill (+ parent
÷ 10).

A family is one kind of work and its branches, and every parent has work of its own.
What only gathers skills is the name of a page: Tailoring, Thievery, the Shrine (ticket 0748).

| Parent | Children |
|---|---|
| Woodcutting | Forestry |
| Mining | Prospecting |
| Archaeology | Restoration |
| Carpentry | Boatbuilding |
| Smithing | Blacksmithing, Weaponsmithing, Armoursmithing, Jewelry making |
| Alchemy | Healing |

Stand-alone skills (no parent, no child): Digging, Fishing, Foraging,
Tracking, **Roadbuilding**, Firemaking, Masonry, Pottery, Bowcraft,
Cooking, Meditation, Fighting, Bare hands, Axes, Swords, Knives, Hammers, Polearms, Archery, **Ghost
Hunting**, **Storytelling**, Shields, Butchering, Ranching, Cloth tailoring, Leatherworking,
Lockpicking, Stealing, Prayer and Channeling.

### 5.1 What was cut, merged and added (ticket 0222)

Nick's list, 2026-12-22:

| | Skills | Now |
|---|---|---|
| Cut | yoyo, puppeteering, toys, toy making | gone, with the Pastimes page |
| Cut | catapults, trebuchets, ballistas, war machines | gone, with the Siege page |
| Cut | papyrus making, thatching, taunting | gone |
| Merged | hatchet, small, large and huge axe | **Axes** |
| Merged | shortsword, longsword, two-handed sword | **Swords** |
| Merged | small, medium and large maul, clubs, warhammer | **Hammers** |
| Merged | staff, long spear, halberd | **Polearms** |
| Merged | the six kinds of shield | **Shields** |
| Merged | short, reflex and long bow | **Archery** |
| Merged | blades and weapon heads; chain, plate and shield smithing | **Weaponsmithing** and **Armoursmithing** |
| Replaced | paving | **Roadbuilding** |
| Replaced | exorcism | **Ghost Hunting** |
| Replaced | preaching | **Storytelling** |

Only the skills are merged: a longsword and a shortsword are still two
swords, trained as one skill. The agent took two more away with the shape of
the tree, *Nature* and *Tools*: they had no work of their own and were only
parents (11 and 9 children).

**Joined later** (Nick, 2026-12-23, tickets 0390 to 0393), so that every skill is
one a player would name:

| Skill | Now |
|---|---|
| Charcoal burning | **Firemaking**: "one of those useless flavor skills we should discard like yoyoing" |
| Ropemaking | **Cloth tailoring**: string, cord, rope and the net bag. The brooms, mats and nets went |
| Metallurgy | **Smithing**: "part of generic smithing skill or whatever the process for turning iron ore to lump is" |
| Dyes and salves, Remedies | **Alchemy**: "maybe just alchemy" |
| First aid | **Healing**: "combine to Healing" |
| Bowyery, Fletching | **Bowcraft**: "Combine them" |
| Gardening | **Farming**, on a tab of its own (ticket 0350, the agent's default) |
| Livestock, Milking, Taming | **Ranching** (the agent, ticket 0355): one herd, one page, one ladder of work |
| Joinery | **Carpentry**, with its tab kept (ticket 0673): "make joinery use carpentry skill. can keep its own tab though." |
| Hot food, Beverages, Dairy, Milling | **Cooking**, each with its tab kept (ticket 0676) |
| Stone cutting | **Masonry**, with its tab kept (ticket 0696), like Joinery in Carpentry |
| Herb picking | **Foraging**, with its tab kept (ticket 0714) |
| Baking | **Cooking**, with its tab kept (ticket 0705) |
| Onslaught, Footwork, Guard | **Fighting**; the three styles stay as buttons (ticket 0716), named Aggressive, Balanced and Defensive (ticket 0776) |

**Cut later** (ticket 0675): **Locksmithing**, with its tab, its locks and its
strongboxes: "lets just cut it from 1.0".

**Cut later** (ticket 0737): **Traps**. They are goods of Blacksmithing with a tab of their own on
the Smithing page, and are used in fights ([`combat.md`](combat.md) §15).

**Cut later** (Nick, 2026-12-25, ticket 0715): the ten **tool skills** (Hammer,
Pickaxe, Saw, Carving knife, Skinning knife, Shovel, Rake, Scythe, Sickle, Stone
chisel), with the numbers balanced around their being gone;
and **Shield blows**, which nothing used. Bare hands stays for now.

**Cut later** (decided 2026-12-28, ticket 0748): **Tailoring**, **Thievery** and **Devotion**, which
had no work of their own. Tailoring and Thievery are names of pages. Cloth tailoring, Leatherworking,
Lockpicking, Stealing, Prayer and Channeling are skills without a parent. Devotion becomes a level
raised at the shrine, when the shrine is built ([`spirit.md`](spirit.md) §2).

An old save keeps the higher of two levels that became one. Things that are no
more are paid for, with a line in the log, and so are the lessons in a skill
that was cut. A pet that came by a skill that is no
more stays (`pets.md` §3).

### 5.2 The three new skills

Each is an active skill with a page of its own. They come after
upgrading, more smithing and more combat areas, in this order; until one is in
the menu leaves its page out, as every page with nothing on it yet, and the
skill tree names them first under "Not started yet", each with a sentence.

- **Roadbuilding** (ticket 0227, in the game): lay roads from home to the
  places you work, with sand, gravel and stone. A map of your land fills in.
  The answers are the ticket's defaults and Nick may change each:
  - **Six roads**: the dig site, the forest, the meadows, the lake, the mine
    and the trader. The nearest are the shortest and open first.
  - **Three grades**, each laid over the last: sand, gravel, stone. A grade is
    five stretches. The page shows each stretch as a circle, which fills as its
    yards are laid.
  - **A finished stretch** makes its place's work 2% faster for good; the
    trader's makes goods, but not animals, sell for 2% more. A whole road gives 30%.
  - Faster work brings more goods an hour, and the same skill an hour.
  - **Better material goes further**: a load of quality 100 lays twice as far
    as one of quality 1. The bonus is the same.
  - A miss lays nothing and uses half the load. Roads never wear out.
  - When a road's grade is done the work goes on to the next road by itself,
    the same grade first, and with one material used up to a road that takes
    another. It stops only with nothing left to lay, and says why.
  - **The yard**, the page's second tab, breaks rock shards into gravel
    (Roadbuilding 18) and cuts curbstones (46), for the edge of every stone
    road, and cobblestones (70), which pave those to the mine and the trader.
    The other four take flagstones from Masonry.
  - The page opens at Digging 5, with the first sand.
- **Ghost Hunting** (ticket 0228): places that are haunted at night. Swords
  do nothing to spirits, so the player prepares candles, salt, bells and
  herbs; each kind of ghost has a weakness of its own, and the rewards are
  found nowhere else. Combat for people who like crafting.
- **Storytelling** (ticket 0229): gather a crowd by the fire and tell tales.
  Stories are collected while playing, from ruins, big fights and rare finds;
  better ones draw more people, and listeners leave gifts and give a small
  bonus for a while. It is tied to no religion.

## 6. Work with a hand tool

A tool has no skill of its own (ticket 0715). What practice with it gave is part of
the work's skill: work done with a **hammer, pickaxe, saw, carving knife, shovel,
rake, scythe, sickle or stone chisel** counts the skill as a little higher in its
effective skill (`tool_practice` in `tuning/core.ron`): **5%**, but **3.5%** with a
hammer, **2%** with a saw and **1%** with a stone chisel, which are used for only a
part of a craft's work [tune]. Work with any other tool, or with none, doesn't.

A **weapon used as a tool** has a skill, the weapon's. Felling with a hatchet:

- gives Axes **50%** of what the felling gains [tune],
- adds Axes ÷ 10 to the felling's effective skill.

So felling a tree trains Woodcutting, Axes and the characteristics Might and
Quickness.

## 7. Characteristics

Our own names for Wurm's seven body, mind and soul stats (the full Wurm set
is renamed, see `naming.md`):

| Ours | Group | What it does here (per point above 10) [tune] |
|---|---|---|
| **Might** | Brawn | +0.5% melee and archery damage; +1% carry per gathering trip; −0.3% damage taken |
| **Endurance** | Brawn | **+15 minutes on the time away that counts** (Nick, 2026-12-21: "probably inc offline idle limit"); maybe also faster healing and longer meals, open |
| **Finesse** | Craft | +0.1 defense in combat; +0.1% success on fine work (jewelry, furniture, arrows) |
| **Reason** | Craft | +0.2% success chance on making and improving (62% becomes 64% at 10 points); +1 work-order slot at 15, 20, 30 and 40 |
| **Quickness** | Craft | −0.2% time on every action (−6% at 40); +0.3% swing speed |
| **Resolve** | Spirit | +0.5% enchant power; +0.3% prayer success; resistance to creature spells |
| **Attunement** | Spirit | +1% favor pool and favor regeneration; +0.2% rare-find chance when foraging |

- The groups are ours (ticket 0223): Brawn is Might and Endurance, Craft is
  Finesse, Reason and Quickness, Spirit is Resolve and Attunement. A skill's
  help from its characteristic is 0 at 10, +2 at 40 and +5 at 100.
- All start at **10**, a number of our own (proposed; Nick to confirm, open
  question Q21). The group values (Brawn, Craft, Spirit) are the
  averages, shown but never trained.
- Each skill has **one main characteristic (2% of every gain) and one second
  (1%)**, chosen by what the work is like in this game (ticket 0222; the
  table is in [`roster.md`](roster.md) §5). The gain shrinks as the
  characteristic rises.
- Pace target [tune]: **15 in the first week**, **25 after two months**,
  **40 after about a year** of normal play. They never reset: they are the
  game's slow meta progression. We add no prestige loop.

## 8. Familiarity (per action)

Each action has its own **Familiarity** from 0 to 100 that rises by one
completion at a time, success or not. It is our answer to Melvor's
per-action mastery, but **never spent and never pooled**.

| Familiarity | Completions needed (total) | What it gives [tune] |
|---|---|---|
| 20 | 100 | +1 effective skill, −2% time, the lowest QL made a little higher |
| 60 | 1,000 | +3, −6% |
| 100 | 5,000 | +5, −10%, QL from 80% of the best up (60% at first) |

At ~5 s an attempt, Familiarity 100 is about 7 hours on one action. Planned:
a small chance to keep an input.

## 9. Pages and groups (the sidebar)

Child skills are **tabs on their host page**, so 46 skills fit on **30 pages
in 8 groups**.

**Nothing is hidden for want of a level, it has a padlock** (Nick, 2026-12-24,
ticket 0424). A page stands in one of three ways:

- **Open**: one of its skills has work that can be done.
- **Locked**: it has work in this version, but none that can be done yet. It is
  in its usual place in the menu, dim, with a padlock. Pointing at it says what
  opens it ("Opens at Digging 5"). A click shows what the page is for, what
  opens it, how far the player is, a button to the work that gets there, and
  what waits on it.
- **Empty**: nothing is behind it in this version (Archaeology, Ghost
  Hunting, Thievery, Shrine, Meditation, Storytelling). The menu leaves it out.

A group whose pages are all locked is folded at first, with a padlock and how
many they are; it opens by itself with its first page. Homestead opens with the
first thing that can be built or loaded, Collection after an hour of work or
with the first pet or rare find. Gear is open from the start. The same rule
holds inside a page: a shop that sells nothing yet, a free tool with no work
yet, the ranch's den, every ore and every kind of corpse are listed with a
padlock and what opens them. Two things stay secret until they are found:
recipes to discover, and rare finds.

**What opens is told of** (ticket 0392): a skill or a page that can be worked for
the first time is news, once. A notice says what it is and where, and a click on
it goes there; the log and the away report have a line; its row in the menu and
its tab say New until the player looks. Several at once are one notice. What a
new world has open is no news, but a skill beside a page's first one, such as
Forestry, is told of after six jobs on that page, once the guide has moved on.
The padlock goes at the same moment. What is closed says what opens it: in the
menu, on the skill tree, and on a tab ("Opens at Carpentry 8").

| Group | Pages |
|---|---|
| Gathering | Woodcutting (+ Forestry), Mining (+ Prospecting), Digging, Fishing, Foraging, Archaeology (+ Restoration), Tracking, **Roadbuilding** |
| Refining | Firemaking, Masonry, Pottery |
| Crafting | Carpentry (+ Boatbuilding), Bowcraft, Smithing (Smithing, Blacksmithing, Weaponsmithing, Armoursmithing, Jewelry making), Tailoring (Cloth, Leather), Alchemy (+ Healing) |
| Kitchen | Cooking, Butchery |
| Husbandry | Farming, Ranch (Ranching) |
| Combat | Combat (Fighting and its modes), Arms (6 weapon and shield skills), Archery, **Ghost Hunting**, Thievery |
| Faith | Shrine (Prayer, Channeling), Meditation |
| Character | Character (characteristics, the skill tree, Talents), Tools (every kind of tool), **Storytelling** |

Plus fixed rows: Bank, Pantry, Shop and Homestead over the groups; Collection,
Log and Settings under them.

## 10. Release phases

Every id ships in every build; phases only decide which **actions** exist.
The three new skills come next after what is planned now (§5.2).

| Phase | Highlights |
|---|---|
| Slice | gathering, cooking, carpentry, the forge, the first fights |
| Next | Roadbuilding, then Ghost Hunting, then Storytelling |
| Homestead | stations as projects, farm, ranch, faith, meditation, cloth and leather |
| Breadth | armour, jewelry, bows, taming, priesthood, boats, exploration, thievery, every weapon |

## Where this came from

Wurmpedia *Skills*, *Characteristics*, *Affinity*, *Sleep bonus* (gain peaks
near 50%, gain is linear in action time, children feed parents without tool
bonuses, some skills gain nothing on failure, per-attempt cap) and the
roster in [`roster.md`](roster.md). The list of skills began as the source
MMO's; ticket 0222 cut, merged and added to it, and set the families and which
characteristics a skill trains for this game. Numbers are ours.

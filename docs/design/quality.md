# Quality

Status: Proposed by the agent, 2026-12-19; Nick to confirm. §5 and §6
(upgrading and wear) decided 2026-12-22, but for the defaults §6 names.

## Decided

Nick said yes on 2026-12-22 to building upgrading with our own steps and
numbers (tickets 0220 and 0221).

**Nothing breaks.** Nick, 2026-12-22 (ticket 0231): "I don't think we should
allow gear or tools to break, so no dmg accum, instead just QL lowering, to a
floor of 1. Bc ppl dont wanna come back to a broken tool they spent a lot of
time making". And the same day, on repairing: "so probably combine repair and
imp". So there is no damage, no repairing and no Repairing skill: upgrading is
the one system for a thing's quality.

The right tool or material raises a thing's quality step by step toward your
limit. The steps, the formulas, the limits, what a miss does and wear are
set for this game, below.

## Summary

Every item has a **quality level (QL) from 0 to 100**, shown with 2
decimals in lists and 4 in the item's detail (`QL 71.38`, `71.3812`). QL is
the game's main "loot" axis (pillar 1). It decides how well a tool works,
how hard a weapon hits, how much a meal nourishes and what the Trader pays.

- **Gathered** things get their QL from your skill, your tool and the node
  (each node has a QL cap).
- **Made** things get their QL from your skill, your tool and the QL of the
  inputs, and **start below their potential** on purpose.
- **Upgrading** raises a tool's, a weapon's or a shield's QL in passes of
  five steps, each with the right tool or material. It is its own activity.
- Stackable materials keep **one bank slot**, their units apart by quality
  band inside it; a craft uses the best first, the worst first, or one band.
- Use **lowers** the QL of tools and gear, slowly and never below 1. Nothing
  breaks. Each remembers its **best**, and getting back to it is quick, cheap
  and sure; by default it happens as you work.
- Now and then work comes out **rare, supreme or fantastic**.

## 1. What QL does

| Item | What higher QL gives [tune] |
|---|---|
| Tool | Faster actions (up to −30% time at QL 100), higher effective skill (up to +10), better QL of what it makes. Its metal gives something of its own ([`smithing.md`](smithing.md) §2) |
| Weapon | More damage (×0.5 at QL 0 to ×1.5 at QL 100) |
| Armour | More damage reduction |
| Food | More Nourishment, longer Talents |
| Station (forge, oven, loom...) | Bigger station bonus (speed, QL cap), longer fuel |
| Material | Higher QL of what is made from it; each upgrade pass worth more |
| Anything | Sale value (see `economy.md`) |

What counts is the QL a thing has now, worn or not. A cheap weapon stays
usable because its damage goes evenly from ×0.5 at QL 0 to ×1.5 at QL 100.

## 2. QL of gathered things

```
target = lower of (node's QL cap, what your effective skill allows)
         + what a rare tool adds (3, 6 or 10), and one of hard silver (2)
result = somewhere between 60% and 100% of target (seeded roll),
         the low end rising with Familiarity
```

- **Nodes have caps**: a young birch caps at 20, a mature one at 40, an old
  one at 60, a very old one at 80 [tune]. A vein's cap is its ore's own
  (iron 40, up to 85 for the last star metal), and half a point more for each
  level of Prospecting; one searched for has 5 more [tune].
- **Veins are found** (decided 2026-12-23). Mining is work at a rock face: it
  always gives stone, and each success may uncover a vein of an ore the player's
  level reaches. How they work is in [`progression.md`](progression.md) §8.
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
- New items **start low** (often half their potential) so upgrading has room
  to work: make it, then upgrade it.

## 4. Stacks, quality bands and which units a craft uses

- Stackable things (ore, lumps, logs, planks, grain, meat, cloth, herbs...)
  sit in **one bank slot per item**. Inside it the units are kept apart by
  **whole quality** (all of 37 to 38 together, ticket 0725), each with its count and its
  **exact average QL**. Only those there are any of are kept. The slot shows the average of all.
- What the player sees and picks are the **six colored bands** (from 0, 20, 40, 60, 80 and 95), each a
  range of whole qualities.
- **Best** and **worst** go by the whole qualities: of a band's units the best (or the worst) go first. A unit
  taken has the average of its whole quality, so it is less than one point from its own.
- **Which units a craft uses** is the player's choice, kept for each craft
  (ticket 0380): **Best first** (unless told), **Worst first**, or **Only**
  one band, the worst of it first. The chance, the quality and the count shown follow it. With one
  band only the work stops when that band runs out and says so. It holds for
  crafts, upgrades, building and loads, and for loose tool heads too.
- **What may be used** is the player's choice too, wherever any of a kind will do
  ("any fuel", "any plank", "any meat"). See below.
- What feeds a gathering or a prayer (bait, candles) and what brings a worn
  thing back to its best takes the worst first: its QL changes nothing there.
- A sale of part of a stack takes the worst first, and so does a bundle; the bank can sell or
  bundle one band by itself. A better band is worth more, so what sells only in bundles
  at low quality may sell one by one at high quality (`economy.md` §3). A meal eats the best first.
- **Split stack** (an option on any stackable): choose a QL line, say 40.
  Units at or above it go to a second stack, so you can keep good lumps for
  upgrading while cheap ones feed bulk work. One split per item, so the bank
  never explodes into one slot per QL.
- Rare, supreme and fantastic materials keep their **own stacks**.
- Tools, weapons, armour, jewelry and other gear are **single items**, each
  with its own QL, best QL, rarity, enchants and maker's mark. They take no bank slot, and
  plain copies of one lie in one tray with their count (`economy.md` §3).

### What may be used of a kind

Tickets 0660 to 0662. A click on a need of any of a kind opens a list of all that fits,
held or not, with a switch each and a button that leaves that one alone on.

- **What is off is never used**: live, away, in a load, in an upgrade or by itself.
- **Fuel** is one choice for the whole game. For any other kind the choice is the recipe's
  own. **Applies To** says which holds, and changes it: **This Recipe**, or **All Recipes**, all
  that takes that kind (ticket 0727). A click on **This Recipe** gives each its own choice back.
- Fields and beds, pens, compost, the troughs and the bow have a choice each, as a recipe does.
- **When what is on runs out the work stops** and names what is off: "No allowed fuel left.
  Birch log is switched off". A click on that opens the list. The count of what is held, the
  most that can be made, the forecast and "Can make" count what is on alone.
- Where the player said nothing and locked what is on, the stop names the lock.
- Best first, worst first or one band holds among what is on.
- **Everything is on at first** but the fuels worth more than wood ([`stations.md`](stations.md)
  §3). An item says so itself (`asked`).
- One rule decides it, `rules/src/allow.rs`, and whatever uses a thing up by its kind asks it. The test
  `whoever_takes_any_of_a_kind_asks_the_rule` names each file that reads kinds for another reason.
- **Named by the player, so not asked there**: a hearth's fuel, a cure of the bag, a meal, a
  seed, a cutting, what a new dish is tried with, a rare unit. A rare thing is never used without being picked.

### Which tool is used

Tickets 0664 and 0667. **The tool with the highest quality is used. A rare one and one of a better metal
count as some quality more**: 3, 6 or 10 for the rarity, 3, 6 or 12 for the metal
([`smithing.md`](smithing.md) §2). Of those as good as each other the one
in use stays in use, then a locked one goes first, then the one worn most
([ADR-0019](../adr/0019-plain-copies-of-single-things-are-counted.md)).

**The metal counts only at work it helps.** Black bronze does nothing for an upgrade, so there a
black bronze file counts as an iron one of its quality. Two works of one skill may use two tools:
both are told of as used.

**The player may pick another**, by its item ("Steel hatchet"), for all work or for one skill's.

- A skill's own pick goes before the one for all work. Picking for all work clears every
  skill's own for that kind of tool. "The best one" can be a skill's own pick too.
- Of the item picked, the best is used, so a better one of it is taken up by itself. One of
  another metal isn't, however good.
- When the last of the item goes, the game picks again. The pick stays, and holds once there
  is one again.
- Wear changes no pick. A locked tool is used as any other.
- It is the same live and away, and the save keeps it.
- It is picked at the head of a page of work and on the Tools page ([`ui.md`](ui.md)), with one
  click, and one click on "Best one" gives it back. The bank's **Use for all work** does what it says; where
  that would clear a skill's own pick it opens the window first.

### The free tools

Ticket 0709. Nick, 2026-12-25: they are named as stone and have a drawback, so that players want
to upgrade to iron. The Trader's free tools are of rough stone or rough wood, and that is
an effect of the material like a metal's ([`smithing.md`](smithing.md) §2), written once:

- **Work is 10% slower** with one. The free sword swings 10% slower, the free shield blocks 10%
  less often. [tune]
- They stay at QL 5 at most, wear and get back to that like any other, and never break.
- The game takes any other tool, weapon or shield first, whatever the qualities, unless the
  player picked the free one.

### Bowls, jars, jugs and crucibles

Tickets 0690, 0691, 0700 and 0710. **Work turns out better with the right ware, and is done as well without one.**

| Ware | Better with one |
|---|---|
| Clay bowl | soups, stews, broths, porridges, puddings, fools and white sauce |
| Clay jar | preserves, dried fruit and raisins, salves and tonics |
| Clay jug | every drink |
| Crucible | steel and the finer metals, not bronze, pewter or brass |

- It adds 1 quality at quality 0 and 4 at 100, on top of the skill, the materials and the tool.
- **It never breaks and is never used up.** Nick, 2026-12-25: a ware is optional in
  a recipe already, and players would dislike one that breaks.
- One of each is enough for good, for every unit of a load of the jar shelf too.
- The one that adds most is used, locked or not. Lock only keeps it from being sold.
- A rare one is used like any other and adds 3 more, a Masterwork 6 and a Fabled 10, as a rare tool does.
- One more in the stack, however poor, takes nothing away, and "Sell lower" leaves the best one.
- It is no lack. With none held the sheet shows it dim, and a click goes to where it is made.
- The first time work ever uses one of a kind, a notice says so, or the report of the time away, and
  that it is never used up. The hint of a ware and the bank's sheet of it say that too.
- With a bank so full that the better thing would need a slot of its own, none is used, and
  the sheet says so, a load's too.

## 5. Upgrading

Ticket 0220 has the rules, 0221 the page (`ui.md` §3). **Upgrade** is a tab
on Smithing and Carpentry, from skill 5. It works on the tools, weapons,
shields, armour and jewelry those trades make, each by the skill
that makes it, not on loose heads or crates. A worn thing gets back
to its best there first, at any skill (§6); the free tools and stone ones do only
that.

Work goes in **passes** over one thing. A pass is five steps, always in the
same order. Each step uses a tool or one unit of a material:

| Pass | 1 | 2 | 3 | 4 | 5 |
|---|---|---|---|---|---|
| Metal | Heat (any fuel) | File (a file) | Quench (any fat or oil) | Temper (any fuel) | Polish (any grit) |
| Wood | Trim (a saw) | Patch (a plank) | Pin (a hammer) | Sand (any grit) | Oil (any fat or oil) |

Grit is rock shards, sand or chalk. Fat or oil is animal fat, which the
Trader sells too, lard or nut oil.

- **A step works or misses.** One that works sets its part aside. The
  quality rises **once, at the end of the pass**. With no miss it is a
  **clean pass**, worth a quarter more.
- **A miss** loses its part, the clean bonus and the material. It never
  takes quality.
- **Your limit** comes from your skill alone. Better tools and materials make
  each pass worth more and poor ones less; none is ever refused.
- A pass left half done waits on the thing.
- Work stops for a reason it names: the quality asked for, your limit, out of
  a material, no tool of a kind. Work with no end goes on at the limit,
  which its own skill gain raises.

**The numbers**, all ours, in `tuning/core.ron`. `Q` is the thing's
quality.

| Your skill (its parent, characteristic and Familiarity in; no tool) | 0 | 20 | 50 | 80 | 95 |
|---|---|---|---|---|---|
| Your limit | 15 | 40 | 68 | 92 | 100 |

| `Q` | 0 | 20 | 30 | 40 | 60 | 80 | 100 |
|---|---|---|---|---|---|---|---|
| A step's difficulty | 2 | | 18 | | 46 | | 92 |
| A whole pass adds | 3.2 | 2.2 | | 0.8 | 0.22 | 0.07 | 0.04 |

- Within 8 of the limit a pass adds less, down to a quarter of it.
- A tool or material as good as the thing counts in full; 20 better ×1.2, 20
  worse ×0.8, 60 worse ×0.4.
- A step takes 16 s, 6 s at the least; it teaches 0.06 a 10 s, as the best
  smithing recipe does. There is no better or worse quality to train on: the
  chance of success already teaches most near what you can just do.

**What it comes to**, with tools and materials about as good as your skill
(measured; `crates/game/tests/upgrade.rs` holds the game to it):

| From → to | At skill | Passes | Time | Teaches |
|---|---|---|---|---|
| 10 → 30 | 15 | 16 | 21 min | +4.5 |
| 30 → 50 | 35 | 33 | 35 min | +2.5 |
| 50 → 70 | 55 | 103 | 1 h 30 | +2.8 |
| 70 → 90 | 80 | 271 | 3 h | +1.1 |

At skill 35, goods of quality 12 take 46 minutes for 30 → 50 and goods of
quality 48 take 31.

**It is no way to earn**: at any skill, what upgrading adds to a thing's price
is at most a fifth of what an hour of making at that level is worth, all it uses
made too (`economy.md` §2; a test).

Priests: whether they can upgrade is ticket 0004's question, still open.

**Clay** (Pottery 5, ticket 0337): pare (carving knife), smooth (grit), fire
(fuel); restored with clay.

**Cloth and leather** (ticket 0341) are upgraded on Tailoring's Upgrade tab
from level 5 of each trade:

| Trade | Steps | Brought back by |
|---|---|---|
| Cloth | steam (cooking pot), patch (cloth), darn (thread), hem (needle), press (flat iron) | any cloth |
| Leather | scrape (carving knife), patch (leather), stitch (laces), oil (fat or oil), burnish (cloth) | any leather |

**Stations** (Masonry, ticket 0746): cut, trim (stone chisel), lay (the station's own material), dress,
smooth (stone chisel). The rules are the same; a station has no rarity and doesn't wear
([`stations.md`](stations.md) §2).

**Later trades** (rows come with each trade; the kettle, the iron and the like
come with them):

| Trade | Steps |
|---|---|
| Stone | score (punch), dress (maul), grind (grit), seal (fat or oil) |

## 6. Wear, and getting back to the best

Ticket 0231.

- **Use wears.** After each 10 minutes of use a thing loses a thousandth of
  the QL it has, never below QL 1. A tool wears by the time it works, a weapon
  by its swings, a shield and worn armour by the swings of the foe. Dying
  counts as an hour of use. What lies in the bank doesn't wear.
- A tool of bronze or sky steel wears **half as fast**, whatever it is used for.
- So 12 hours of use take **7%** with nothing keeping a thing up: QL 50 ends
  the night at 46.5. It is the same live and away, and at any QL (a test holds
  every kind of work to a tenth at most).
- **Nothing breaks**, vanishes or becomes useless, and no work or fight stops
  for wear. The free tools too.
- **Getting back**: below its best, an attempt takes **1 lump, plank or
  stone**, by what the thing is made of, the plainest held, and **6 seconds**,
  and brings back up to **5 QL**. It never fails and asks for no skill. It
  teaches the thing's craft by how much it brings back: a night's wear is worth
  a few hundredths of a level at most, so wearing things down is no way to train.
- It is the first part of an upgrade, not a thing of its own: the player picks
  how far to go, and one forecast covers the way back and the way up. **Its
  best** goes back and no further, whatever there is to do it with, and then returns to the work or the fight it
  took the place of, also while the game is closed.
- A worn thing **sells by the QL it has now**. Getting back never makes more
  than was lost.

**The agent's defaults, told to Nick and still his to change** (they are not in
his words above):

1. **A thing remembers its best QL**: what it had when it was made, bought or
   found, or what upgrading last brought it to.
2. **"Auto-repair"** is one switch on the Tools and Arms pages,
   on at first. When something in use has lost **1 QL**, one unit of its
   material brings it back before the next attempt, or between two foes. It
   never goes past the best. With no material the work goes on, and a notice
   says so once.
3. The numbers above.
4. Stone tools are seen to on Smithing's tab, the free wooden ones on
   Carpentry's, until masonry has a page.

### Work clothes

Ticket 0341. Aprons, smocks, gloves, shoes and packs go in four places of their
own (body, hands, feet, back) beside armour, and **put themselves on**: for each
work the owned one that helps it most is worn, as the best tool is used. They
help by their quality: at 100, a body piece makes its work 4% faster, gloves 3%,
shoes 2%, and the three packs give a 2, 4 or 8% chance to find double when
gathering. They never change how much skill an hour teaches, are never worn in
a fight, wear with the work they help and are kept up with the tool. The best is
the highest QL with its rarity's help; what is in use is marked everywhere
(`ui.md`, *What is in use is told of*).

## 7. Rarity: rare, supreme, fantastic

*Supreme* and *fantastic* are the ids in the data. The player reads **Rare,
Masterwork, Fabled** (`naming.md` §2). Every number is in
`content/tuning/rarity.ron`.

**The lucky moment.** About once in 6 hours of work or fighting (3 to 9, evenly;
1 to 3 until the first find) the job under way is a lucky one. If it works, one
thing it brings is rare; if it fails, the moment is gone and the next wait
starts. Nothing on screen says that a moment is here.

- The wait counts time, never jobs. It stands still while the character does
  nothing, is dead, or only brings a worn thing back to its best. So it does while a
  vein is searched for or a trail followed, where most tries bring nothing and would waste it.
- Attunement shortens it, by 0.37% a point above 10.
- It is the same away: 12 hours always hold at least one.
- The rare thing is **one unit of the dearest** that came: of what was made,
  gathered, found, or dropped by a foe. An upgrade's step makes the thing itself
  rare; one as rare already gains 2 quality instead.
- It comes at the best quality the job could give, and finds room in a full bank.

**The tier.** A job that never fails gives a Fabled 1 time in 400, a Masterwork 1
in 32, else a Rare. Both are divided by the job's chance (25% at least), so hard
work gives fewer finds and better ones, and every job the same Masterworks an
hour.

**What each tier does:**

| Kind | Rare (silver) | Masterwork (gold) | Fabled (ember) |
|---|---|---|---|
| Tool: its work | 5% faster | 10% faster | 20% faster |
| Tool: quality of what comes of it, and its help in upgrading | +3 | +6 | +10 |
| Bowl, jar, jug, crucible: quality of what is made with it | +3 | +6 | +10 |
| Weapon: damage | +6% | +12% | +20% |
| Shield: chance to block | +3% | +6% | +10% |
| Armour, a full set: less damage taken | 3% | 6% | 10% |
| Bed: Rested earned | +25% | +50% | +100% |
| At home (furniture, a stove, a lamp): counts as so much more quality | 10 | 20 | 30 |
| Meal: all it gives | ×1.5 | ×2 | ×3 |
| Meal: lasts | 6 h | 12 h | 48 h |
| Elixir: lasts | ×1.5 | ×2 | ×3 |
| Sells for: what stacks (a rare thing worth less than 1c sells in bundles too) | ×50 | ×500 | ×5,000 |
| Sells for: single things and food | ×10 | ×100 | ×1,000 |

**Nothing takes a rare thing by itself**: no work, no meal eaten alone, no
upkeep, no "sell worse". Rare tools, weapons, shields, beds, bowls, jars, jugs,
crucibles and things at home are used, as that is what they are for.

**Using rare material.** On the workbench the player picks rare units for a
recipe and sees the odds first. It is made **once**, then the work it took the
place of goes on.

- Chance of a rare result = 20% × rare units ÷ all units; 80% where parts are
  fitted together (cloth and thread). Fuel counts as no unit. A tier comes out as
  it went in, or not at all.
- **The one part** (ticket 0789). Where parts are fitted together and the job takes exactly
  one unit of the part whose rarity the product keeps, that part's tier passes for certain:
  a Rare head on a plain shaft makes a Rare pickaxe, a Masterwork head a Masterwork. So does
  the band of a ring with a stone. Other rare units still count by their share: a better one
  may bring its own tier, and a Rare shaft alone is no certainty. Where the job takes more
  than one unit of the part (a mail shirt's links), all go by share.
- A try that fails keeps the rare units and is made again. Out of plain
  material or a tool, it stops and they stay.
- Rare or not, the job teaches more and turns out better:

| For each rare unit | Rare | Masterwork | Fabled |
|---|---|---|---|
| Teaches as much as this much of the work, at most 10 levels a job | 15 min | 2 h | 24 h |
| Quality, times its share of the units | +10 | +20 | +30 |

**Questions for Nick**, with what the game does until he says otherwise: at most
10 levels a job (without it a Fabled log takes a beginner from 20 to 92); small
things like planks and nails can be rare too; the names of the tiers (Q14); the
odds of 20% and 80%.

**The wishbone** (ticket 0395). A great corpse holds one 1 time in 10, about one in
three weeks for a fighter. Used on a single thing that isn't locked, it makes it one tier
rarer for certain, and is used up. It goes up to **Masterwork** (`raise_to` in the
tuning), so that a Fabled thing comes from luck alone. It is never sold, and the bank
asks before one is used.

**Sure material** (tickets 0765 and 0782 to 0787). One unit of it stands for one ordinary unit
in a recipe that makes a single thing, one a job. The thing is Rare for certain, a Masterwork 1
time in 32 and a Fabled 1 in 400, whatever the difficulty. A miss keeps it. It is taken only
when the player picks it, needs no bank slot, and "Select All Shown" leaves it out. There are three:

- the **prime hide**, for leather, from the champion stag trail at Tracking 92 (`progression.md` §8);
- the **pure lump**, for a metal lump or mail links, from a pure seam;
- the **clear heartwood**, for a log or plank, from an ancient tree, from Forestry 92 (`wood.md` §3).

## 8. Stations

Stations (campfire, forge, oven, kiln, loom, spinning wheel, bed, altar...)
are built as **projects** on the Homestead page: a checklist of parts, each
part an action in some skill. A station's QL is the average of its parts and
scales its bonus. The slice starts with a campfire, a forge and anvil and a
cooking pot already built.

The hearth, the forge, the oven, the smelter, the kiln, the charcoal yard and
the storehouse are in the game: [`stations.md`](stations.md) has their grades and
what each gives. Proposed for the others [tune]:

| Station | Bonus |
|---|---|
| Loom, spinning wheel | needed for cloth |
| Bed | allows Rested to build while away (see `actions-and-time.md`); bed QL raises the rate |
| Altar | +prayer success, a faith bonus for your deity |
| Storage shed, larder | +bank slots, food storage |

## Where this came from

The idea of quality from 0 to 100, raised by work, is an old one in crafting
games. Upgrading's steps come from the crafts themselves (metal is heated,
filed, quenched, tempered and polished), and its numbers, like the rest here,
are ours: worked out in ticket 0220 and measured with the game's own content.

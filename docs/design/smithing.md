# The smiths' trades

Status: Proposed by the agent, 2026-12-23 (tickets 0320 to 0324); Nick to confirm

Three trades beside Blacksmithing, on the Smithing page's tabs, and what comes
of them: arms, armour worn in six slots, and jewelry.
**Metal has a character, a type of weapon has a use, and slow small parts are
what a player leaves for the night.** Every number is ours and may be tuned.

## 1. What each trade is for

| Trade | Its idea | At the screen | Left overnight |
|---|---|---|---|
| Smithing | melts ore, and mixes metals into better ones | pick what the ore becomes | alloys |
| Weaponsmithing | five groups, each good at something | a weapon in 12 to 70 s | arrowheads |
| Armoursmithing | three weights, six pieces, a bonus for a full set | the next piece | mail links |
| Jewelry making | the metal says how strong, the stone what for | set a stone | cut gems |

The slow part of each trade stacks, takes one lump, and never loses it to a
miss. So a night of it doesn't stop for want of room or metal.

A tab with nothing open has a padlock and says what opens it. Weapons
are open from the start, for the iron shortsword (its blade needs Blacksmithing 6, as the
first weapons of Weaponsmithing do), armour at 8, jewelry at Smithing 8,
bronze at Smithing 8.

## 2. Metals

A recipe over a metal opens at the metal's **rank** plus the thing's own step.
It never opens before the level of Smithing that makes the metal (`lump` in the
data: iron 1, bronze 8, steel 19, folded steel 34, sky steel 70; ticket 0747).
Its difficulty is the metal's **hard** plus the step; it takes the metal's
**slow** times the thing's time.

| Metal | rank | Edge | Heft | Guard | Slow |
|---|---|---|---|---|---|
| Iron | 0 | 1.00 | 1.00 | 1.00 | 1.0 |
| Bronze | 4 | 0.92 | 1.06 | 0.90 | 1.0 |
| Steel | 20 | 1.12 | 1.10 | 1.10 | 1.3 |
| Folded steel | 42 | 1.24 | 1.20 | 1.20 | 1.8 |
| Sky steel | 66 | 1.36 | 1.36 | 1.30 | 2.6 |

**Edge** is the share of damage of what cuts or stabs, **heft** of hammers,
**guard** what armour takes off. Bronze is no step under iron: it makes better
hammers and worse blades. Other alloys are for goods: pewter, brass, bell
metal, hard silver, rose gold, electrum, black bronze, pale gold, evenbright.
In the data these are a material's `vars`; `worth` prices the things of it.

### What a tool's metal gives

Asked for and decided by Nick, 2026-12-25 (tickets 0663 to 0669). Tools come in six
metals, and each is good at something:

| Metal | First tool | Hard | Slow | A tool of it | Counts as |
|---|---|---|---|---|---|
| Iron | | | | nothing special | 0 |
| Bronze | 8 | 16 | 1.0 | works 2 points more often; wears half as fast | 3 |
| Steel | 20 | 28 | 1.3 | 5% faster | 6 |
| Hard silver | 42 | 52 | 1.7 | +2 quality of what comes of the work | 6 |
| Black bronze | 71 | 79 | 2.2 | 6% chance of a second one | 6 |
| Sky steel | 73 | 81 | 2.6 | 12% faster; wears half as fast | 12 |

- It holds for every kind of tool, at any quality and rarity. The metal's `tool:` in the
  data says it once; a tool's own row says nothing of it. A sword is no tool and gets nothing.
- **Counts as** is the quality the metal is worth when the game picks a tool by itself
  ([`quality.md`](quality.md) §4), at work the metal does something for. The player may pick another.
- **The Almanac says it too**, with what metals give weapons and armor ([`ui.md`](ui.md), *Almanac*).
- **It is said in one line** wherever a tool is seen ("Steel: 5% faster"): the bank's sheet, the
  recipe, the Upgrade tab, the Tools page, the list to pick from and the hint at a page's head.
  At work a metal does nothing for, the hint says "No bonus for this work". The list speaks of all
  the work its picks are for: "No bonus for Tailoring", or "(not for this work)" after what it gives
  to the skill's other work.
- **A second one** is twice what was gathered, harvested, cut from a corpse or made in a
  stack. Where one single thing is made, a piece is built or a road is laid, the materials
  come back in its place. Upgrading, sowing, tending and prospecting have no second one.
- **Quality** goes to what is gathered, harvested, made or built. At an upgrade the tool
  counts as 2 better.
- Faster work teaches the same an hour, as everywhere.

**A tool opens once its metal can be made.** Whoever has every skill at the level of a metal's
first tool can make the metal, from its ores up: bronze at 8 (copper ore), steel at 19, hard
silver at 42, black bronze at 71, sky steel at 70 (the ore's smelting). So **First tool** and
**Hard** are the tools' own (`tool_rank`, `tool_hard`), and weapons and armor keep theirs above.
Sky steel comes 2 levels after black bronze, because its scythe opens at 90 and no tool later.

**A crucible** makes steel and the finer metals better, and so the star ores ([`quality.md`](quality.md) §4).
Bronze, pewter and brass take none.

**What an hour brings**, in percent more than with an iron tool of the same quality. It is the
mean over the work of the last 25 levels, counted in what the goods sell for, with the time the
materials take. The test `every_metal_is_worth_its_tool_and_none_is_best_at_everything` prints it
(ticket 0669). Hard is work that succeeds less than 80% of the time.

| Level, quality | Work | Bronze | Steel | Hard silver | Black bronze | Sky steel |
|---|---|---|---|---|---|---|
| 25, 25 | Gather, easy | 2.3 | 5.2 | 7.2 | 6.0 | 12.3 |
| 25, 25 | Gather, hard | 2.9 | 5.2 | 7.1 | 6.0 | 12.2 |
| 25, 25 | A stack, easy | 1.5 | 2.5 | 7.3 | 6.0 | 5.7 |
| 25, 25 | A stack, hard | 2.0 | 2.5 | 7.3 | 6.0 | 5.7 |
| 25, 25 | One thing, easy | 1.0 | 2.5 | 7.3 | 3.0 | 5.7 |
| 25, 25 | One thing, hard | 2.1 | 2.5 | 7.3 | 2.7 | 5.7 |
| 50, 45 | Gather, easy | 2.2 | 5.2 | 4.0 | 6.0 | 12.2 |
| 50, 45 | Gather, hard | 2.8 | 5.2 | 4.5 | 6.0 | 12.2 |
| 50, 45 | A stack, easy | 1.5 | 2.5 | 4.4 | 6.0 | 5.7 |
| 50, 45 | A stack, hard | 1.9 | 2.5 | 4.4 | 6.0 | 5.7 |
| 50, 45 | One thing, easy | 1.2 | 2.5 | 4.4 | 3.0 | 5.7 |
| 50, 45 | One thing, hard | 1.9 | 2.5 | 4.4 | 2.8 | 5.7 |
| 85, 80 | Gather, easy | 1.8 | 5.2 | 7.1 | 6.0 | 12.2 |
| 85, 80 | Gather, hard | 2.6 | 5.2 | 6.5 | 6.0 | 12.2 |
| 85, 80 | A stack, easy | 1.4 | 2.5 | 5.4 | 6.0 | 5.7 |
| 85, 80 | A stack, hard | 1.8 | 2.5 | 5.4 | 6.0 | 5.7 |
| 85, 80 | One thing, easy | 1.2 | 2.5 | 5.4 | 3.0 | 5.7 |
| 85, 80 | One thing, hard | 2.0 | 2.5 | 5.4 | 2.7 | 5.7 |

Sky steel is the best at gathering. For what is made at 50, black bronze is the best where the
goods stack, and sky steel where one thing is made at a time. A new tool of the next metal is
behind an upgraded one of the last: it takes some upgrading to be the better one.

### The tools

The tab lists the tools of one metal at a time: of the best with at least half its recipes open, until the player
chooses another or all in the menu of metals. The choice stays until the game is closed, as the
list's other filters do, and **Clear filters** goes back to the first. A metal still closed has a padlock
there and what opens it. A search looks through all metals until one is chosen.

Built in tickets 0665 and 0666. Each is made in all six metals, on Smithing's **Tools** tab, by
Blacksmithing. Only the flat iron isn't made in black bronze: it is used for nothing but upgrading
cloth, and an upgrade has no second one (ticket 0695). The iron ones open as they always did and are
named for their metal too ("Iron pickaxe"). In another metal a tool opens at the metal's first
tool's level plus its step.

| Tool | Lumps | Step | Made of |
|---|---|---|---|
| Hammer | 1 | 0 | head, shaft |
| Carving knife | 1 | 3 | blade, handle |
| Saw | 1 | 4 | blade, handle |
| Hatchet | 2 | 5 | head, shaft |
| Needle, file | 1 | 5 | in one |
| Stone chisel | 1 | 6 | in one, with a handle |
| Frying pan | 2 | 6 | in one, with a handle |
| Sickle | 1 | 7 | blade, handle |
| Pickaxe | 2 | 8 | head, shaft |
| Shovel | 2 | 10 | blade, shaft |
| Flat iron, fishing spear | 2, 1 | 12 | in one, with a handle or a shaft |
| Cooking pot | 3 | 14 | in one |
| Scythe | 3 | 17 | blade, shaft, handle |

A dredge (ticket 0774) is one tool, in steel alone: three lumps, two planks and six tarred cords, at
Blacksmithing 70. It digs the lake bed, from a coaster.

- **A tool's value** is the metal's `worth` (bronze 30, steel 70, hard silver 130, black bronze
  360, sky steel 720) three times for one lump, five times for two, eight for a pot, nine for a
  scythe; two times for a needle, a file and a chisel, and four for a pan, which take little work. No shop sells one.
- **Fitting** a head is as hard as the metal's first tool's level and 3.
- **A miss** loses half the lumps, rounded down: one lump or one head is never lost.
- **Caskets** of iron hold bronze tools, of silver and gold steel ones, and the jeweled one sky
  steel. The wooden one holds iron.
- Not made of metal: what is of wood or stone as it is (rake, rod, trap, loom, quern, mortar,
  whetstone), and the free tools.

## 3. Weapons

Fourteen types in five metals, listed by metal like the tools. The iron shortsword and its blade are on
this tab too, but are the blacksmith's work: they need and raise Blacksmithing.
What a group is good at is the same at any quality:

| Group | Hurts by | Good at |
|---|---|---|
| Swords | cuts | longsword and greatsword: +3 to hit |
| Axes | cuts | the widest range of damage |
| Hammers | blunt | half of the foe's armour doesn't count |
| Polearms | stabs (the halberd cuts) | +2 to +4 defence |
| Knives | stabs | quick, and 8% more critical hits |

**Two-handed**: the shield stays in its slot, blocks nothing and doesn't wear.
It is back the moment a one-handed weapon is in hand.

## 4. Armour

```
taken off a blow of a kind = sum over the pieces worn:
    part of the slot x what the weight takes off that kind x guard x (0.5 + quality / 100)
  + a whole plate set's 4%                                        at most 60%
```

Parts: head 15%, body 35%, arms 12%, hands 8%, legs 20%, feet 10%. Every
piece counts for its part of every blow, so nothing is drawn.

| Weight | Blunt | Cuts | Stabs | Bites | Fire | Frost | Swings | All six |
|---|---|---|---|---|---|---|---|---|
| Banded (iron, bronze, steel) | 11 | 16 | 10 | 15 | 5 | 5 | 2% slower | swings 3% faster |
| Mail (iron, steel, folded, sky) | 8 | 28 | 16 | 25 | 4 | 4 | 4% slower | +2 defence |
| Plate (iron, steel, folded, sky) | 22 | 30 | 27 | 30 | 8 | 4 | 8% slower | 4% less of every blow |

**Dragonscale** (ticket 0334) is made here too, from what grown dragons leave: six
pieces at Armorsmithing 60 to 80. It takes 28 to 40 off every kind of blow by itself,
4 more as a whole set, slows nothing, and a miss uses up no scale (`combat.md` §10).

(Percent, a whole iron set at quality 50.) A set counts by its weight, metals
mixed. Every piece takes a **lining**: a pelt, or cotton. Metal shields block
1% (buckler), 3% (heater) or 5% (tower, swings 4% slower) more often.

## 5. Jewelry

Slots: neck and two rings. **Rings help work, necklaces help in fights**, so
nothing is changed between the two. The metal sets one step, the quality the
steps: `1 + quality / 10`.

| Metal | rank | A step |
|---|---|---|
| Copper | 0 | 0.1% |
| Brass | 14 | 0.15% |
| Silver | 29 | 0.2% |
| Gold | 45 | 0.3% |
| Electrum | 61 | 0.4% |
| Evenbright | 83 | 0.5% |

| Stone | In a ring | In a necklace |
|---|---|---|
| Rock crystal | more skill gained in all work, 0.4 of a step | to hit, in points |
| Garnet | refining and crafting faster | more damage |
| Amethyst | success when making, 0.4 of a step in points | defence, in points |
| Topaz | gathering faster | swings faster |
| Sapphire | kitchen and husbandry faster | wounds heal faster, 3 steps |

Jewelry asks for the Smithing that makes its metal as well (gold 56). A stone is cut and set from
the level it can be found at: amethyst 35, topaz 56, sapphire 60.

Two rings add up, two of a kind too. Setting a stone never fails. A ring with
no stone isn't worn: it only sells, or takes a stone. Jewelry never wears.

## 6. Wearing

- The **Gear** page has the character with its slots, what is owned for the one
  picked, best first, and what all of it comes to. It shows once something for
  the body, the neck or a finger is owned. A ring goes on the bare hand; with
  one on each, in place of the one picked on the page, or of the cheaper one
  when it is put on from the bank.
- What is made or bought goes on by itself when its slot is empty. Nothing
  worn is ever swapped by itself.
- What is worn isn't sold. A bare hand uses the best weapon or shield owned, as
  before, so the hands have no *Take off*.

## 7. Locks and strongboxes

Cut from 1.0 with Locksmithing (Nick, 2026-12-25, ticket 0675): "lets just cut
it from 1.0". An old save is paid what its locks and boxes sold for. A bank that is
over its room without its box loses nothing and takes nothing new until there is
room.

## 8. Upgrading and price

Each trade upgrades what it makes from its own skill 5, on the one Upgrade tab,
with the five steps of metal (`quality.md` §5). Prices follow `economy.md` §2:
a minute of work is worth about the same across the trades of a level.

## 9. For Nick, each with what is built

1. Bronze as another character, not a step below iron. **Yes.**
2. A small bonus for a full set, metals mixed. **Yes.**
3. Rings for work, necklaces for fights. **Yes.**
4. New armour goes on by itself when the slot is empty. **Yes.**
5. A two-handed weapon: more damage, no shield. **Yes.**
6. Strongboxes that add bank slots. **Cut with Locksmithing (ticket 0675).**
7. New weapons are forged in one step; tools with a haft stay in two. **Yes.**
8. The names folded steel, sky steel, black bronze, pale gold, evenbright,
   banded. **As written.**

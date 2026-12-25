# The smiths' trades

Status: Proposed by the agent, 2026-12-23 (tickets 0320 to 0324); Nick to confirm

Four trades beside Blacksmithing, on the Smithing page's tabs, and what comes
of them: arms, armour worn in six slots, jewelry, locks and a bigger bank.
**Metal has a character, a type of weapon has a use, and slow small parts are
what a player leaves for the night.** Every number is ours and may be tuned.

## 1. What each trade is for

| Trade | Its idea | At the screen | Left overnight |
|---|---|---|---|
| Smithing | melts ore, and mixes metals into better ones | pick what the ore becomes | alloys |
| Weaponsmithing | five groups, each good at something | a weapon in 12 to 70 s | arrowheads |
| Armoursmithing | three weights, six pieces, a bonus for a full set | the next piece | mail links |
| Jewelry making | the metal says how strong, the stone what for | set a stone | cut gems |
| Locksmithing | locks to sell, boxes that make the bank bigger | the next lock | lock parts |

The slow part of each trade stacks, takes one lump, and never loses it to a
miss. So a night of it doesn't stop for want of room or metal.

A tab with nothing open has a padlock and says what opens it. Weapons
open at Blacksmithing 6, armour at 8, locks at 10, jewelry at Smithing 8,
bronze at Smithing 5.

## 2. Metals

A recipe over a metal opens at the metal's **rank** plus the thing's own step.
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

## 3. Weapons

Fourteen types in five metals (the iron shortsword stays Blacksmithing's).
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

## 7. Strongboxes

| Box | Locksmithing | Bank slots |
|---|---|---|
| Cash box | 8 | 3 |
| Strongbox | 21 | 6 |
| Iron chest | 37 | 9 |
| Steel safe | 53 | 13 |
| Vault | 71 | 18 |

Only the best one owned counts. Sold, the bank keeps what it has and takes
nothing new until there is room.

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
6. Strongboxes add bank slots, the best one counts. **Yes.**
7. New weapons are forged in one step; tools stay in two. **Yes.**
8. The names folded steel, sky steel, black bronze, pale gold, evenbright,
   banded. **As written.**

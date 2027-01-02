# Economy

Status: Proposed by the agent, 2026-12-19; Nick to confirm

## Nick's words

> "yes"

(2026-12-22, to: "drop the iron coin and use just copper, silver and gold ...
Prices stay the same, only the names shift up one." §1, ticket 0224. The prices
themselves went to a hundredth later: §1, ticket 0719.)

(On the pantry in §3 and the free tools in §4 too. The rest is an agent
proposal.)

## Summary

Single-player, so there is no player market. Money comes from the
**Trader** (who buys anything) and **contracts** (deliveries at a minimum
QL). It goes on **bank space**, starter and replacement **tools**, a few
things you can't make yet, and **rare stock** from a travelling merchant.
QL and rarity set every price.

## 1. Coins

**Decided** (Nick, 2026-12-22, ticket 0224): three coins.

| Coin | Worth |
|---|---|
| Copper (c) | the smallest |
| Silver (s) | 100 copper |
| Gold (g) | 100 silver |

Prices are written like `1g 20s 5c`. There is no iron coin.

**Every price is a hundredth of what it was** (ticket 0719), so that a purse is a number a player can
read. What took so many hours to afford still takes as many. Two things follow:

- **A worth is counted in hundredths of a copper, and paid in whole copper** (ADR-0018). Goods sold
  together are added up and rounded down once. What is bought is rounded up. What costs less than a
  copper is sold in packs, such as "50 for 1c".
- **What brings less than 1c apiece sells only in bundles** (§3, *Bundles*).

A save from before is moved over once, its coins divided by a hundred and rounded up.

Income targets [tune]:

| When | Typical income |
|---|---|
| First hour | about 10c an hour selling made goods |
| Day 3 | about 1s an hour |
| Week 2 | about 10s an hour |
| Month 2 | 1g a day from contracts and high-QL goods |

## 2. Sale value

```
price = base value of the item
      × QL factor
      × rarity factor
      × the road to the trader (2% better a stretch, 30% at most)
      × 40%, the Trader's share
```

| QL | 1 | 10 | 20 | 30 | 50 | 70 | 80 | 90 | 100 |
|---|---|---|---|---|---|---|---|---|---|
| QL factor [tune] | ×0.12 | ×0.28 | ×0.46 | ×0.64 | ×1.0 | ×2.2 | ×2.8 | ×3.4 | ×4.0 |

Rarity: Rare ×50, Masterwork ×500, Fabled ×5,000 for what stacks; ×10, ×100 and
×1,000 for single things and food (`quality.md` §7). Selling all luck brings adds at
most a tenth to what any work earns. Base values are written at QL 50
(a birch log 0.02c, an iron lump 0.05c, a hatchet 1.20c [tune]).

So **raising QL pays more than making more**: one QL 90 hatchet is worth
about 7 QL 20 ones. That is pillar 1 in the economy.

**What an hour is worth.** A minute of work, with everything it uses made by
the same hands, is worth about the same in every craft of a level, at quality
50 (`cargo run -p tarrowby-idle --example worth` prints what is far off):

| Level | 1 | 5 | 10 | 20 | 35 | 50 | 70 | 90 |
|---|---|---|---|---|---|---|---|---|
| Hundredths of a copper a minute [tune] | 60 | 70 | 80 | 100 | 160 | 290 | 510 | 920 |

This only finds a price that is off. What a player really earns is measured apart, below.

**What an hour really earns** (ticket 0778). The best work of each level, sold to the Trader, with the time
to gather and make all it uses, and every skill, tool and material at that level
(`--example worth -- spread` prints the whole ranking):

| Level | 10 | 20 | 30 | 45 | 60 | 75 | 90 |
|---|---|---|---|---|---|---|---|
| Best work, an hour | 5c | 14c | 27c | 94c | 3s 49c | 9s 40c | 28s 54c |
| Best gathering, an hour | 3c | 7c | 12c | 38c | 1s 26c | 3s 15c | 10s 40c |

**No work earns far more than the next** (decided 2026-12-31). Of the best action of each skill, at each of those
levels, the limits are:

| Compared | At most |
|---|---|
| The best to the second | 1.2 times |
| The second to the third | 1.15 times |
| The best to the fifth | 1.6 times |
| The best to the tenth | 2.2 times |
| The best to the best gathering | 3 times |
| The best to any skill | 10 times, but for those on a list with a reason |

- These are the most there may be, not aims. The best work should change with the level.
- A great beast pays, prize and loot together, half to twice an hour of the best work of its level. It is rare, so
  it may stand outside the steps above; so do rare finds.
- The best foe of a place brings about a third of the best work or more by its plain drops. That is played out by
  hand when foes or drops change, not in the test. The crags don't reach it yet.
- The dearest thing a **sure material** makes Rare for certain (`quality.md` §7) earns at most 85% of the best
  work, over the hours one unit takes at the best pace (ticket 0788), with the tool or ring fitted
  from a part it made Rare counted too (ticket 0789). If it passes that, the wait for the material
  grows, and no price falls. At 99 a pure lump brings about 20%, a clear heartwood about 6%, a prime hide about 3%.
- Searching for star sapphires and cutting them each earn a third to a half of the best work at 80, where they open.
- Healing always pays, somewhere in the middle, with no limit of its own.
- The limits and the list are in `balance/targets.ron` (`spread`), and the test `crates/game/tests/prices.rs` fails
  past one, naming the two works and the level. Pets, lessons, meals, practice with a recipe, the farm, the ranch and what
  burns by itself aren't counted.

Breeding animals to sell is good money on top of work: from level 50 a perfect ranch of plain coats adds about a
third of what the best work of its level earns, measured as above, and about twice that with the rarest coats
(`ranch.md` §5, ticket 0780). An animal's price never falls,
however many are sold, and buying one to sell again never gains. The road to the trader raises the price of goods,
not of animals.

A bowl, jar, jug or crucible is never used up (`quality.md` §4), so it adds no minutes. `--example worth`
marks what is over its band only with one of quality 100.

**What a made good is for.** Every good has a use: some work, building, road or boat takes it, it is
worn, eaten, burned or shot, or it helps at home. What is only sold is on a list by name in
`crates/game/tests/goods.rs` (ticket 0694), and the test fails for a new good with no use, and for
one on the list that has got one. A part that only goes into things that are sold counts as sold.
On the list are garden pieces, great lights, hangings and rugs, dyes, some jewelry, and finds
such as antlers and amber.

## 3. The bank

| What | Proposed [tune] |
|---|---|
| Model | one slot per item (per rarity, and per split if you split a stack); stacks are unlimited; tools, weapons, gear and their single parts take **no slot** (ticket 0722), nor do rare things (below) |
| Start | **64 slots** |
| Buy more | +8 slots from the Trader, **20c** for the first, ×1.5 each time, up to 20 times (192) |
| Build more | homestead projects add slots: a storage shed +16 (Carpentry), a stone storehouse +32 (Masonry) |
| Chests | an oak chest 4 slots, a cedar chest 8; the best eight owned count (`wood.md` §4) |
| Food and ingredients | in the pantry, which takes no slots (below) |
| Full bank | gathering, mining, harvests and fights go on, and what has no room goes to the hold (below). Crafting and butchering stop, for they use things up. Adding to an existing stack never stops, nor does food |

Built: search, sorting, tabs by kind, lock, sell one or all, sell worse, bundles, choosing many (below). Planned:
tabs of the player's own, placeholders, splitting a stack, links to the Almanac.

**Rare things take no slot.** Decided: 2026-12-30. A Rare, Masterwork or Fabled stack counts toward no slot,
used or shown, so a full bank always takes one.

**The hold.** Decided: 2026-12-30. What a full bank has no room for waits in the hold (ticket 0755):

- It takes what is gathered, mined, harvested, felled or collected from animals, a foe's drops, and what
  is found beside other work. Such work never stops for want of room. Auto-Sell comes first: what it sells never
  gets there. A great beast's drops all come into the bank, room or not.
- It has room for **10 kinds** [tune], any amount of each; a kind is what would take one slot. More of a
  kind that is in it adds to it.
- What can wait where it is never pushes a kind out: ore in its vein, a grown tree, a ripe crop and what an animal
  gave wait there while the hold is full and has none of their kind. A notice says so once.
- What is in it stays as long as the player likes, also while away and while the game is closed.
- When one kind too many comes, the kind worth least as a whole, by what it would sell for, is thrown away, the new one
  counted among them. Of two worth the same it is the older. A notice says so and the away report counts it. A
  pile is told of at once. What goes a few at a time is told of every five minutes [tune], with all that went since.
- Nothing in it is used by work, sold or bundled, and it counts as owned for nothing. The records count a
  thing when it is taken into the bank.
- The player takes one kind into the bank (with a free slot, or a stack of it there), takes all that fits, the oldest
  first, throws one kind away, or throws all away. Only what the question showed is thrown away: what comes while it
  is open stays.
- Time away and time played fill it the same way.

**Tools and gear** (ticket 0722) take no slot, so a full bank never refuses one and never stops the work that
makes it. Plain copies of one item and rarity (not in use, not locked, never worn down or changed) lie in
**one tray with a count**, however many there are. The tray shows their average quality; its sheet has how many there
are, from what to what quality, how many of each color, and what is used in their place. The color picks some of
them, as with a stack. What is done to one is done to the best, a sale and a bundle take the worst first. The one in
use, a locked one and one with something to remember have a tray each. The Upgrade tab lists the copies the same way:
the one in use, and the others with their count.

The whole list of bank tools (meeting what Melvor Idle 2 added):

- **Sort** (ticket 0711), the bank and the pantry each in its own way: the default
  order (like things together), name, quality, amount, or value (what the whole slot sells
  for; what can't be sold counts as 0). A second button turns the order round. It works with the
  search and the tabs, and is kept when the game is closed. A slot keeps its place while work
  changes what is in it, and a new thing goes where it belongs. All is sorted anew when the
  page is opened or an order picked. There is no order by newest: a stack doesn't know when it came.
- **Show** (ticket 0738): each slot says its name or its quality (`ui.md`).
- **Search**, **tag tabs**
  (named by the player, with an icon), **placeholders** (an empty slot
  keeps its place).
- **Filters** by group (wood, metal...), by QL band, by rarity.
- **Lock** an item so it can't be sold or used up: no work, upgrade or meal by
  itself takes from it, and what lacks it says that it is locked.
- **Sell below QL...**: sell every unit of an item under a QL line in one go
  (respecting locks). It never takes a single thing that is in use, nor a rare thing. Of a
  stack that is used up, arrows and cures, it sells the units under the line, in use or not.
- **Split stack** at a QL line (see `quality.md` §4).
- An **item panel**: QL (and the best it was, while worn), rarity, enchants, maker, value, "where from"
  and "what uses it" links to the Almanac.
- Badges: QL as a coloured bar under the icon (grey under 20, green 20-40,
  blue 40-60, purple 60-80, orange 80-95, gold 95+); rarity as the frame.

### Bundles

Decided: 2026-12-26. Source: ticket 0719. How it is counted: ADR-0018.

- What brings less than 1c apiece sells only in **bundles**. A bundle pays whole copper. How many go in
  one is by the item, its rarity and its quality: the better they are, the fewer it takes. At quality 50
  it is 125 nails or 3 hatchets for 1c.
- Making one is a step of its own in the bank. "Turn into bundle (125)" asks how many, and shows the
  bundles, the items used, the items left over and what they sell for. With too few it is off and says how
  many more are needed.
- The worst go in first. With a quality band picked, only that band goes in, and the size, the most there
  can be and the pay are the band's. The size is set when the bundle is made and no bonus to prices changes it. What
  it pays goes by the prices on the day it is sold.
- Goods in a bundle are only for sale: no recipe, meal, fire, quiver or "sell worse" takes them. Work that
  lacks one says that it is in a bundle, on the material's line and beside Start, and a click shows it. A bundle **breaks up** again at any time and
  gives back the very same items.
- A locked thing is neither bundled nor sold.
- Bundles have a slot of their own in the grid, in an open crate that its icon stands in and a count such as `11x3`. A stack
  and its bundles share one bank slot. Single things, such as tools, take none, in a bundle or not.
- What sells one by one keeps Sell one and Sell all. A stack with both kinds in it has all the buttons.
- Selling a bundle of rare things asks first, as any rare sale does.

### Auto-Sell

A recipe whose goods bring coins can sell them as they are made (ticket 0733). Each recipe has its own "Sell Below", a
quality, off at first, and "Keep Rare", on at first.

- It judges only what this work makes from now on, as it is made. Below the quality it is sold; with Keep Rare all above
  common rarity stays. What the bank had before is never sold.
- Goods of a stack that is locked stay. So does the best of what the character uses: the first of its kind, one that is
  put to use, and one better than every other he has of an item in use.
- Worth 10c or more by itself, it is sold at once, for what the bank pays for one alone. Goods worth less are **saved
  up** with the recipe: those worth 1c or more are sold ten at once, those worth less as soon as there are enough for a
  bundle, at the bank's size. Each sale pays the bank's price for all of it together, as a sale is paid in whole copper:
  a thing worth 1.9c brings 1c alone, and ten of them 19c.
- What is saved up takes no slot, and no work uses it. "Take Back" puts it in the bank. A lower Sell Below puts back
  what is saved up and not below it, and Off all of it (ticket 0744). With no room in the bank it stays saved up, and
  the window says why; what isn't below the mark is never sold.
- The recipe's sheet has the button "Auto-Sell Off"; while it sells it is lit and says under which quality ("Auto-Sell <"
  and the quality with its gem), and the line under the pointer says whether rare ones are kept. Its window has Sell Below Quality (steps of 5 and 1, and
  Off), Keep Rare, and Saved Up with how many there are of how many a sale takes.
- Skill, luck and records are as if the goods were kept. A full bank doesn't stop work whose goods are all sold.
- Time away does the same, and its report and the log say how many were sold and for how much. No notice comes for a sale.
- Gathering, building and upgrading have no Auto-Sell.
- The guide counts goods sold this way for a goal to make them, not for what its next recipe takes.
- When a later version makes two recipes one, the rule has what both saved up, the lower Sell Below (none, if either
  had none), and Keep Rare if either had it.

### Choosing many

Ticket 0735. In the bank and in the pantry.

- **Select** in the bar begins it, **Done** ends it. A click on a tray then ticks it. **Select All Shown** ticks
  all that the tab, the search and the filters show, also what is out of sight; **Clear** lets go of it.
- Filters, only while selecting. They work together, and with the tab and the search:
  - **Use**: Only for Selling, or Useful. Only for Selling is what the rules never use by itself and nothing takes: no
    work, building, road, boat, plot, pen or wish. What goes into a thing that is only sold (a dye) is Useful, and so is
    what the player can't use yet. Seeds, crops, dirt and clay are Useful at any quality. The pantry has no such
    filter: all of it is of use.
  - **From**: the skill pages that give something in the open tab, in the sidebar's order, and Other for what is only
    bought or was there from the start. Each has its icon and a tick box: any number can be ticked, and what comes
    from any of them shows. The menu stays open until a click elsewhere, and All on top unticks them. An item with
    several sources is under each. A page stays ticked, and in the menu, when nothing of it is left; with nothing of any
    of them, the grid says that nothing matches. The button shows their icons, with the name of one alone or the number
    of several.
  - **Rarity**.
  - **Quality**: below a whole number or from it on.
- A filter never unticks anything. The quality looks
  inside a tray: it shows, and a tick means, only the copies of that quality. A tray keeps the last qualities
  ticked of it. Bundles go whole, by the quality they show. A thing by itself goes by the best quality it
  had, as with Sell Below: a spare worn down to 25 that is 80 once repaired is not below 30.
- The sheet says how many stacks and items are ticked, what they sell for, how many bundles they make and what those
  sell for, and what is left out: locked, in use, never sold, only in bundles, too few for a bundle, worth nothing.
- What is locked or in use can't be ticked, and is let go of when it becomes so. It isn't ticked again by itself.
- **Sell** and **Turn into Bundles** ask once, in a few lines with the label at the left and the number at the right:
  the items (and the bundles they make), how many are rare, what they sell for, and what stays because it isn't
  bundled. The question says when the work that runs would stop. The sheet beside it tells what else is left out.
  The rules of a sale and of bundles are those above: each thing is sold and bundled with its own kind.
- **Sell** never makes bundles. What brings less than 1c apiece goes through **Turn into Bundles** first, so that a
  player knows that a mass of it is sold. The question before a sale says how many are left out for that. With nothing
  ticked that can be sold, **Sell** is dark and the sheet says why.
- The bundles that Turn into Bundles makes are ticked, with those of the same thing that were there: Sell is the next
  click.
- What is worth nothing, as a crude tool, stays: a choice never sells anything for 0. A thing's own Sell still lets it
  go for nothing.
- A large sale takes a few frames. It is finished before the player leaves the page or the game, or opens another save.
- What is ticked isn't saved, and goes when the player leaves the page.
- Sorted by quality, a tray lies by its best copy with the best first, and by its worst with the worst first.

### The pantry

Decided: 2026-12-22. Source: ticket 0217. Nick's words: "Ok sure", to "I'd give
food and ingredients their own space, separate from the bank". The game has
about 700 foods, and the bank opened with 32 slots then.

- Food and ingredients are kept in the **pantry**, its own row under Bank. It
  has **no limit** and takes no bank slot, so food never stops work, a
  fight or a purchase for want of room. A walk or a cast that also finds things
  the bank keeps (a branch, a minnow) leaves behind the ones with no slot and goes
  on. (Changed 2026-12-23: it used to stop at the first one. Work that stops by itself
  while it could go on is the worst that can happen to an idle player: Nick, demo 15.)
- Everything the bank does with an item works there: search, tabs (dishes,
  drinks, ingredients), sell, lock, Eat, Auto-eat.
- Which of the two keeps an item is a fixed rule (the agent's), never a choice
  the player makes. The pantry keeps:
  - what can be eaten or drunk;
  - what the Cooking page makes (flour, dough, butter, salt);
  - any kind of thing only its recipes ask for by kind (any herb, any fish),
    even where one of them has another use: nettles, shrimp;
  - any other ingredient that nothing but cooking uses (rock salt, bones).
- The rest stays in the bank: a branch, which smokes fish and also makes a fish
  trap; bait (worms, minnows); a pot, a quern and its stones.
- The larder first proposed as a building with room for food is dropped.

## 4. The Trader

Always available from the Shop row in the sidebar.

**Buys**: anything not locked, at 40% of its value above, what is cheap in bundles (§3). Bulk sell with a
quantity box, "all", "all but 1".

**Gives away** a stone or wooden tool of each kind that work needs (hatchet, pickaxe,
hammer, carving knife, saw...), a stone sword and a wooden shield, all QL 5, free, worth nothing when sold, and
shown only to a player with nothing of that kind, so no one is stranded
without a tool. Better tools are made. Decided: 2026-12-22. Source: ticket 0214
(the sword and the shield: ticket 0219).
Nick's words: "just make them uniform across the board in QL and being free".
They are worse than any made one ([`quality.md`](quality.md) §4, *The free tools*).

**Sells** (at the prices in `shops.ron`, whole copper a purchase; what is cheaper comes in a pack):

| Stock | Notes |
|---|---|
| What upgrading uses | animal fat at QL 20; a stone file for nothing |
| Kitchen foods | milk, fowl, mutton, pepper, raisins, ginger, cinnamon, sugar, lemon and eggs, at QL 40 |
| Bank slots | as above |
| The Seed stall | a first sowing of every crop, from the level it is grown at, at twice its value |

**The travelling merchant** [tune]: once per game day a cart brings **3
special offers**: a tool or weapon at QL 40-60, a rare ingredient or seed, a
meditation rug, a recipe scrap. It leaves after a day. A small "come back
later" reason that is never mandatory.

## 5. Contracts (the notice board)

Our own take on a task board (not Melvor's Slayer or Township tasks). From
the Homestead phase.

- The board shows **3 contracts**, refreshed once per game day; you can
  swap one a day for free.
- A contract asks for a delivery **at a minimum QL**: "20 iron lumps at QL
  30+", "a hatchet at QL 50+", "6 trout stews at QL 25+", or a hunt: "bring
  4 wolf pelts".
- Reward: **1.5× to 3× the sale value** in coins, sometimes plus a recipe,
  a seed, a rug, or a cosmetic.
- Contracts scale with your skills, so they always ask for something you
  can just about make: a reason to push QL past "good enough".

## 6. Money sinks

| Sink | Why |
|---|---|
| Bank slots | the classic idle sink, softened by building storage |
| Replacement tools early | until you can make good ones |
| Merchant offers | rare seeds, rugs, recipe scraps |
| Hiring help on projects [later, optional] | pay coins to skip a project part's labour, never its materials |
| Lessons, from level 50 | for coins with nothing left to buy (below) |
| Keeping gear up | a lump, a plank or a stone for each QL or so that use takes |

Not proposed: upkeep or rent (Wurm's deed upkeep). It punishes absence and
breaks pillar 3.

**Lessons** (ticket 0698) are a tab of the Shop. A lesson makes one skill gain 2% more for good, up to 10 lessons
a skill, which is 20%.

- Every skill that rises by itself has a row, tool, weapon and parent skills too. A row below level 50 has a
  padlock and says what it needs. At 100 there is nothing more to learn.
- The first costs 5s and each next 1.35 times the last: 5s, 6s 75c, 9s 12c, up to 74s 47c. All ten cost
  2g 72s 99c.
- At 28s 54c an hour, the best work at 90, one skill takes about 10 hours of selling and ten about 96. At 6s 45c, the
  best at 70, one takes about 42.
- All ten take a sixth off the hours a skill needs. From 50 to 90 a skill takes 66 hours of its best work (mean of 30
  skills, Farming left out), 55 with all ten from the start, and 60 when each is bought as soon as the skill's own
  work could have paid for it. From 90 to 99: 172, 143 and 144.
- The pacing bots buy none and reach what they reached before: nobody needs a lesson to go on.
- When two skills are joined, the higher count stays and what the other's lessons cost is paid back in coins. A
  skill that is gone keeps its count in the save.

## Where this came from

Wurm's coins and its trader NPC; Melvor's bank slots, shop and sell modes;
Melvor Idle 2's bank placeholders, tags and named tabs. Numbers are ours.

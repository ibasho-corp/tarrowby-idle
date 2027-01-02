# The screen: shell, pages and look

Status: Proposed by the agent, 2026-12-19; Nick to confirm, except §5
(Controls): decided by Nick, 2026-12-20, ticket 0010

## Nick's words

> "take heavy melvor idle ui inspiration without outright copying"
>
> (On art) "buy itch assets, u can use claude chrome plugin to browse my itch
> bought packs I have a lot or you can look for packs to suggest me to buy I
> prefer bundles that are on mega sale and have broad coverage of what would
> fit the game"
>
> (On controls, 2026-12-20) "the game should be mouse driven probably no
> keyboard shortcuts tbh just wanna make that clear since visions of shuyi is
> opposite approach"

(Nothing below is decided yet but §5, Controls. The screen size is design
question D02 and the art family D07.)

## Summary

The **skeleton** is the idle-game convention Melvor made famous (a skill
sidebar on the left, a thin header showing what's running, a page of action
cards, a bank grid). The **skin** is ours: a dark, earthy sidebar of soot and
bark, **parchment panels** with iron frames, ember and moss accents, and
**quality and decimals front and centre**. It reads like a woodsman's ledger,
not a web dashboard.

## 1. The shell

One screen holds the whole game while you play. A fixed grid of text cells
(160 × 45 cells of 8 × 16 pixels: **1280 × 720**, as large as the window has room for;
960 × 540 at 6 × 12 waits for ticket 0003's answer and its font) (D02).

```
┌ SIDEBAR ─────┬ HEADER  Smithing  43.271654  · 12g 40s 7c · bank 54/64 ────── [Menu] ┐
│ {game}       │ ► Smithing a hatchet head ▓▓▓▓▓▓▓░░░ 4.2s · meal 32m · rest ▬                │
│ ▼ GATHERING  ├──────────────────────────────────────────────────────────────────────┤
│  Woodcutting 12│ PAGE: header (skill, decimals, gain per hour, parent, characteristic) │
│  Mining       8│        tabs                                                          │
│  Foraging     5│        cards or list | detail                                        │
│ ▼ REFINING   │                                                                        │
│  Firemaking   9│                                                  ┌ toasts ─────────┐ │
│ ▼ CRAFTING   │                                                  │ +3 iron lump 31.2│ │
│  Carpentry   10│                                                  └─────────────────┘ │
│  Smithing    43│                                                                      │
│ Bank · Pantry│                                                                        │
│ Shop         │                                                                        │
│ Homestead    │                                                                        │
│ Brawn  20.41 │                                                                        │
│ Craft  12.12 │                                                                        │
│ Spirit 19.73 │                                                                        │
└──────────────┴ HINT  click to start or stop · right-click an item for its menu ──────┘
```

| Part | What it shows |
|---|---|
| **Sidebar** (left, 28 cells) | our 8 groups as folding headers (Gathering, Refining, Crafting, Kitchen, Husbandry, Combat, Faith, Character); every page with something in this version has its row from the start, dim and with a padlock until it can be used ([`skills.md`](skills.md) §9); a group of padlocks alone is folded at first and says how many they are; each row shows the page's main skill as a whole number and a 1-pixel bar under it for the **fractional part**; a small marker on the page now running, and a square on one where something waits; a folded group carries both, and New, for the pages it hides; a tab that opens at a level of a skill already worked (Joinery at Carpentry 8) is marked New on its page's row and on itself until it is looked at, without a notice; fixed rows: Bank, Pantry, Shop and Homestead on top, then the groups, then Collection, Log, Settings; the footer shows Brawn, Craft and Spirit |
| **Header** (4 rows) | the **active strip** on every page: what's running, its progress bar and a Stop; the meal's time left and Rested; coins, bank slots used, and the **Menu** button (pause, back to the title). The page's name and its skill with **all 6 decimals** are in the page's own head. Planned: favor (for followers), the next work order |
| **Page** | the page's own layout (below) |
| **Hint row** (bottom) | what a click does on the thing under the pointer, in words; it **names no key** (§5) |
| **Toasts** | top-right over the page's painted place, merged ("+7 birch log, quality 31.20" rather than seven toasts), each kind can be turned off, and stays so; a failed try only floats "Failed" and is counted in the Log. None shows while a window is open: what came meanwhile shows once it is closed, none left out |
| **Modals** | a framed box over the dimmed page; the sidebar, header and the game itself keep running |

## 2. The look

**[`look.md`](look.md) proposes the look the game now has (ticket 0504) and
replaces the palette and the shapes below**, which stay until Nick confirms
it. The quality bands' limits and rarity on the frame are the same in both.

### Palette (proposed)

| Role | Colour | Used for |
|---|---|---|
| Soot | `#1c1915` | sidebar and header background |
| Bark | `#3a2e23` | group headers, frames on dark |
| Iron | `#6b6f73` | panel frames, separators |
| Parchment | `#e9dfc4` | page panels and cards |
| Vellum | `#d8caa5` | alternate rows, locked cards |
| Ink | `#2a2018` | text on parchment |
| Ash | `#d9d2c3` | text on dark |
| Moss | `#6f8f3c` | progress, success, gains |
| Ember | `#d8832f` | the running action, focus, Fabled things |
| Rust | `#a3472a` | damage, wounds, warnings |
| Gold | `#d4b048` | supreme, milestones |
| Frost | `#7da5b6` | faith, favor, meditation |

**QL bands** (a short bar under every item icon): grey under 20, green
20-40, blue 40-60, purple 60-80, orange 80-95, gold 95+. **Rarity** is the
icon's **frame** (silver, gold, ember), so QL and rarity never fight for the
same signal.

### Shapes

- **Rectangular frames with square corners** (iron or wood), not rounded
  cards.
- **Parchment panels** on a dark ground, so the page reads like a ledger.
- Numbers in a fixed-width pixel font; decimals in a dimmer ink.

### Art (D07)

- Until bought art arrives the game draws everything with its own **glyph
  look** (box-drawing frames, pixel bars, coloured letters as icons) and must
  already look tidy and readable that way.
- Then a **picture look** swaps in icons and frames from bought itch.io packs,
  one icon at a time, falling back to glyphs where an icon is missing.
- The family, **decided** (Nick, 2026-12-21, ticket 0008): **Clockwork Raven's
  "Raven Fantasy Icons, Full Collection"** (8,000+ icons covering nearly every
  material, tool, food and creature part in one palette that matches the 18
  Raven Fantasy tilesets Nick owns). In the game since ticket 0502.
- Bought art lives **only in the private repository** and ships inside built
  games; never in the public repository.

## 3. Pages

### Cards (gathering and other one-click skills)

A grid of action cards: up to four in one row, tall; more in rows of four,
low (ticket 0506; how they look is [`look.md`](look.md)'s). Each card:

```
┌ Old oak ──────────── 35 ┐
│ [icon]  62%              │   success chance
│ 5.4s  · QL 38-52         │   time · QL it will produce
│ Skill / hr 1.42 · 611/hr │   skill per hour · items per hour
│ Familiarity 14 ▓▓░░░░░░  │
└──────────────────────────┘
```

- Locked cards stay visible, with "Needs Woodcutting 35" and how far the
  skill is toward it.
- The running card has an ember frame and its own progress bar; a click
  starts or stops it.
- Tabs across the top for child skills (Fell / Grove on Woodcutting).
- Gathering nodes show their **QL cap** and, for veins, quantity left.
- **Tracking** (ticket 0785) has a card for each of its nine trails, with the animal's picture (the
  champion stag's is its great antlers). It
  shows the trail's level, the signs found ("Signs 212 / 420") over a bar, the time left by
  today's odds, and the prime hide, whose picture opens its Almanac page. The bar stays when
  the player leaves the trail. Pointing at the card lists the hide and the small finds with
  their chances, and how many times the trail was finished. A trail above the player's level has a
  padlock.

### Workbench (crafting skills)

A recipe **list** on the left (category tabs, small icons, locked ones
greyed) and a **detail** panel on the right that leads with the **quality
story**:

```
Hatchet head ───────────────────────────────────
Expected QL 18-27  (skill allows 31 · lumps 26.4 · hammer +1.2)
Success 58%  · 11.2s · Skill / hr 1.12 · Familiarity 6
Uses   2 × iron lump  (stack QL 26.4, 140 in bank)
       hammer QL 22.0 (best 23.0) · forge hot 12 min
Makes  1 × hatchet head
Gain   +0.0310 Blacksmithing · +0.0062 Smithing · Hammer, Might
[ Make ]        (planned: Make 10, Add to work orders)
```

**Upgrade** is the last tab on Smithing and Carpentry (ticket 0221; the rules
are `quality.md` §5). On the left, the tools, weapons and shields the trade
works on: what is in use, then spares, in an order that never moves as they get
better or worn. On the right, the one picked:

- its quality, the best it was while it is worn ("Quality 47.00 best 52.00"),
  and *Your limit*, on one rule: a copper mark where it is, a pale
  one at the goal, dark past the limit; and in a line what the goal is good for
  ("At quality 24.00: +1.40 skill, 3% faster");
- how far to go: **+5**, **+10**, **My limit**, **Keep going**, and
  for a worn thing **Repair only**. It can be changed while the work runs;
- the five steps in a row, each with its chance and what it uses. One done has
  a green line, and asks for nothing more. One still to come that lacks
  something is marked. A click on any goes where what it uses is had;
- under it, before Start: the quality it gets to and how long that takes, and
  what it uses, or in red what runs out first and at what quality. While it
  runs, the step's name over its bar. The tray shows the step's own work.

A worn thing is repaired to its best first, in the same work (ticket 0231): the
line under the steps says so, and what is said before Start covers both parts. A
player whose skill is too low to raise it can still choose **Repair only**. A free
stone or wooden thing has no steps: its sheet says that it can be repaired but not
upgraded, and leads to the recipe of a better one ("Make an iron saw"), with the padlock
and what opens it while it isn't open. The Bank's sheet says the same, and has **Better
one** in place of Upgrade (ticket 0709). The Bank's
sheet and the Tools and Arms pages have one button for all of this, **Upgrade**,
which opens this tab on the thing.

**Show** (ticket 0738), beside Select, turns what each tray of the bank and of the pantry says at its foot: the
**name**, as in a new game, or the **quality** with its gem. One choice for both pages, kept when the game is closed;
it works with every order, search and tab, and while things are chosen. The picture keeps its place and its size
(ticket 0751), and the border of rare things, the count and the other marks stay in both. A name has two short lines in the smallest letters. What the first has no room for goes in
the second, and a second line that is still too long slides slowly to its end and back, with a long rest at its start
(one too long by three pixels or less stands still, over the edge of its line);
with less movement set it ends in an ellipsis. The hint under the page says the whole name and the quality of the tray
under the pointer.

**Select** (ticket 0735) is one button in the bar of the bank and of the pantry. While it is on, each tray that can be
ticked has a box at its corner (a bar in it: only some of the copies), and the sheet is that of what is ticked: Select
All Shown and Clear, the filters, what it comes to and what is left out, Sell and Turn into Bundles. Each filter is a
line with its name and a menu: Use (not in the pantry), From, Rarity, Quality. The buttons that move the quality's mark
are there only while it cuts. One menu is open at a time, and a click elsewhere closes it; one longer than the sheet
goes in two columns.

**Make 1 and Start** (ticket 0707). Every recipe that makes something has two buttons:

- **Start**, with the sign of a loop on it, makes one after another until something ends it;
- **Make 1**, under it, makes one: a miss tries again while the materials last. Then the
  character goes back to the work it did before, or else to the last gathering, or stops if
  there was none. The foot says which while it runs. Rare units go in with it alone.

The one that runs turns into Stop. While Make 1 runs, Start goes over to the loop; while the
loop runs, Make 1 is off. Neither is on work that gathers (felling, mining, fishing: cards), on
what is loaded in a station, which has Load 1 and Load all, on a building, which is one thing
and goes back by itself, or on a road.

**When it stops** (ticket 0708). Before work starts and while it runs the sheet says how long
until it stops by itself and why, and about how many more it makes: "Runs out in 2h 14m: iron
lump · about 240 more", "Bank full in 40m 10s", "Done in 1m 58s". It names what comes first of all
that can end it, by the same rules as the work: what is switched off, the quality picked, the
misses, the fire, the room. The same is in the bar at the top of the window, as much of it as there
is room for, and in the report of a time away when the work still goes on. A card has it in the slip
beside it (ticket 0750). A round of plots, trees or animals has no time that can be told: the bar says
"Stops when nothing is left to do". Work that nothing ends says nothing. Code: `rules::work::ends`, `pages/ends.rs`.

**What goes on then** (ticket 0741; the rule is `actions-and-time.md` §1). Beside it, before Start
and while it runs, is the gathering that follows: "Then back to: Nettles". A recipe leaves out the
count first where there is no room for all; a road has it beside the button; a fight has it as
the last line of its log; the ranch has it over the button of the rounds, clear of the products; a building, the
farm's foot and the grove's line have it where they say how long the work takes. The Upgrade tab has it as the last line of its foot, the bar at the top
after when the work ends, where there is room (ticket 0750). When it happens a notice says both: "Stopped: no iron ore left. Back to
Nettles". It never opens the full bank's window, as the character goes on. The report of a time
away has a line for each: "Stopped after 3h 12m: no iron ore left", "Then back to: Nettles, for
4h 48m".

**Bait** (the rule is `actions-and-time.md` §1). The slip beside a water that takes it says how much
faster bait makes it, and what comes without: "2 times as fast with bait. With no bait left, it
goes on without." While it is fished with bait the slip and the bar at the top say "Bait runs out in 2h 10m",
where other work has "Runs out in". The card's own time and fish an hour are those of now, with or
without. The bait's tray on the card leads to where it is had, as ever;
with none held its picture is dim and has no "!", as nothing is wrong. The last bait used up says so in a notice that
leads to where bait is had ("No bait left"), and the report of a time away says when it ran out, as with arrows and
traps. In the Almanac bait is "Optional:
makes it faster" at the water, and the water is among bait's uses.

**Long lists** (ticket 0412). A tab with more than 12 recipes gets a way to
find one; a shorter tab keeps its plain list. Everything is a click but the
words typed in the search box.

- **Search**, beside the tabs: by the name of the recipe, of an ingredient, or
  of a kind it takes ("any herb"). Every word typed must be there. A thing's
  name also finds what takes it as one of a kind: "trout" finds the trout
  dishes and those that take any fish. A mark at its end clears it alone.
- **Can make**: only what can be made now, and what is running.
- **Sort**: by level, or by a food value with the most first, leaving out
  dishes with none of it. Nourishment is compared at quality 50, since it
  grows with quality. Shown only where food is made.
- **All ingredients**: only recipes that take one kind of ingredient, as a
  kind or by name, from a menu of the eleven the tab uses most.
- **Metal** (tickets 0665 and 0712): a tab that makes several things each in several
  metals lists one metal at a time. Any tab gets the menu by what it makes; today they
  are Smithing's Tools, Weapons, Armor and Jewelry. It begins with the best metal
  with at least half its recipes open, or the one the player last chose on any of
  these tabs. **All metals** lists everything. A thing made of one metal only is under
  the metal of its lump (a crown under evenbright). A thing of no metal (a cut gem,
  dragonscale) is listed under every metal. Smelting and trees have one recipe
  for each material, so a menu would hide all but one. Cloth, leather and bows are
  different things, not one thing in several materials; there All ingredients does it.
- **One entry for several materials** (tickets 0768 and 0769): the same work on another
  material is not another row. Planks is one row; its sheet is that of one wood, with
  that wood's level, chance, experience, Auto-Sell and uses. A click on the sheet's log
  opens **Which log**: every wood by level, what is held of it, the planks it makes,
  the level it needs, and a padlock while it is closed. One is picked, also a closed one,
  to read its sheet. The row begins with the wood in work, else the one last picked,
  else the best open one that is held. A look at another wood changes nothing until
  Start, and the row keeps showing the wood in work. Out of its logs, the work goes back
  to the last gathering, never on to another wood. A link and a search open the wood they
  name. Data says which work shares an entry (`one_of`); today it is planks only.
- Healing's list counts and searches **patients** (Nick, 2026-12-25), the others recipes.
- Under the list, how many are listed of how many, and **Clear filters**.
- A row is one line: icon, name, and at the right what the list is sorted by,
  the level or the food value. Before it, a lock and the level needed when the
  skill is too low; else, when ingredients lack, how many are held ("2/3").
  What can't be made now is dim; the hint row says why.
- The list opens on what is running, else on the highest recipe that can be
  made now. The recipe on the sheet stays when a filter leaves it out. Another
  tab or page forgets the search and the kind; Can make and the order stay. A
  link to a recipe clears them all and scrolls to it.

**Discover** (ticket 0413), Cooking's last tab. Finding a recipe is a few
clicks, and every click says at once what it came to. The rules are
`food-and-cooking.md` §5.

- **Left:** what the bank and the pantry hold that goes in some dish not found
  yet, a tray each. With something in the slots, what goes with it comes first, what the
  hint asks for has a lit line round it, and what leads nowhere is dim and
  last. The search finds one by name or kind ("herb"), and clears once it is
  picked.
- **Right, on vellum:** what to cook in, each with how many dishes there are
  to find in it, or how many are possible with what is in; six slots with
  their names; the dish they come to, a question mark until it is learned;
  and a line on it. The pan or pot nearest a new dish lights by itself until
  the player picks one.
- The next empty slot shows what the hint asks for, in grey: a click puts it
  in. When there is none, the line says where it comes from, a click away.
- **Under it, on leather:** what one uses and how likely it works, or why not;
  Clear, and one lit button: Cook, Save recipe (too hard for now), Show recipe
  (known, or just learned) or Stop.
- A new dish has no name or picture anywhere, the header included, until it is
  learned. Then its picture is in its tray, and a toast says "New recipe".
- The work that a new dish took the place of goes on when the dish is done.
- Every other tab says how many recipes are still to find, a click away.

The two-column shape is the genre convention; ours differs in content and
order (QL story first, every input's QL shown, tool and station state shown)
and in look.

### Other pages

| Page | Layout |
|---|---|
| **Roadbuilding** | Roads: a map of your land, home in its middle, a road to each place and what it gives there; the road picked at the right with its three grades, the stretch being laid, what that still takes (a click goes where it is had), how long it takes, how long the material lasts, and the button that lays it. Yard: a workbench. The page of each place has a tag with what its road gives, and a click on it shows the road |
| **Combat** | area picker; your panel (wounds by kind, fight mode, stance, weapon and shield, how often it blocks; its picture holds what you hold; the trap used and the fights it is for, a menu each); the creature's panel (health, variant, weak zone once known, Easy/Fair/Hard/Deadly); the trap it is in; swing bars; a one-line fight log; the drops line and corpse queue. A fight is shown whole on one tab: with a great beast on Great beasts, any other, a camp's too, on Places; another tab has a button that goes there ([`combat.md`](combat.md) §10, §14) |
| **Bank** | slot grid (icon, count, name or QL mark, rarity frame), search, tabs by kind, a menu of orders at its foot (`economy.md` §3), and an item panel with actions (sell, lock, upgrade); planned: own tabs, filters, split, where from and what uses |
| **Pantry** | the bank's page for food and ingredients (`economy.md` §3): tabs All, Dishes, Drinks and Ingredients; no slots to buy, so its foot counts what is there; its own search, order and pick; the meal in the header leads here |
| **Shop** | the Trader's stock and buy-back, bank slots, the travelling merchant's cart, and a tab of lessons with a row for every skill (`economy.md` §6) |
| **Collection** | a tab of pets (a tile each, those to come in shadow) and one of rare finds; the one picked told of on vellum. In the sidebar after the first hour of work, a pet or a find ([`pets.md`](pets.md) §4) |
| **Homestead** | the yard over the whole width at the top: everything built stands in it ([`stations.md`](stations.md) §6); under it every station and project as a tray with one line of what goes on in it; the one picked with its quality and what it gives, and side by side its fire or its loads and its next grade: what the rest takes, how far it is, Build. A click in the yard picks the tray. In the sidebar once there is something to build or to load. Later the notice board of contracts |
| **Kitchen** | a workbench whose last tab, Discover, finds new recipes (above); later the Talents shown once eaten |
| **Farming / Ranch** | plot cards with growth bars; a row for each pen with its animals standing in it, and a sheet of the one picked |
| **Shrine / Meditation** | deity, faith, favor and alignment; prayers left today; enchant list; path ladder with the next level's wait |
| **Character** | characteristics with 3 decimals, the whole skill tree, Talents, path and deity |
| **Tools** | every kind of tool some work takes, in two columns: the one in use with its quality and what its metal gives, one of none held, and with a padlock one whose work is closed, with what opens it. The one picked is told of on vellum: what it adds, Upgrade, and each work it is for, a click away from the window that picks another. Auto-repair at the top |
| **Arms** | a sheet of the weapon and shield skills: a tile each, the picked one told of on vellum with what is held for it, a button that upgrades it, one that puts a weapon or a shield in hand ("Use in fights"), and a way to where it rises, and what hasn't begun, dim. At the list's foot the switch **Auto-repair** |
| **Log** | everything that happened, the away reports, rates per hour |
| **Almanac** | an open book of two sheets of vellum, made from the game's data. First pages: the kinds of things, a picture each; a chapter or a search is one list over both pages. A thing's page: at the left, which stays, its picture, name, what it is, Go There, You Have, Sells For (Quality, Sale Method, Pays; the player's row lit) and Bundle Size; at the right, which scrolls, Builds From, Metal Bonus, Builds Into, Uses, Sources, Related Systems, Related Items (the rest of its armor first, then the same thing of other materials, then what is made of the same). Metal Bonus is on a tool, a tool's part, a weapon, a piece of armor and a trap: the thing itself first, then the same in every other metal by level, each with what the metal gives it: a tool's as the bank says it ("5% faster"), a weapon's, armor's or trap's against iron ("36% more damage", "10% less protection", "71% stronger"), iron "No bonus". Where every material gives the same there is no such list, and what is on it isn't among the Related Items. On a lump it says what its metal gives Tools, Blades, Hammers, Armor and each kind of trap, as far as they are made of it. Of all but an item the left has the facts and the short lists, and the right the rest: a skill its level, Next Levels, Raises, Tools and its work by level; a creature its strength, places, Drops and Butchering; an animal its times, sources and what it gives; a crop its growing, harvest and seasons; a place its requirements, creatures, chests and drops; a building its effect, grades and work; a shop its prices; a casket its money, trail and contents; a water that takes bait its time with bait and without. What is locked has a padlock. Work that needs a fire names any log as its fuel, and the page of any log has that work under Fuel For. A long list shows the first few, by skill, with Show All. Every name leads to its page. Over the book Back, Forward, Contents, the way here (each step a click) and the search. Left and come back to, it is open where it was, scrolled the same. A dish not discovered is only counted; what is locked has a padlock and what it needs. A small book opens it at a thing from everywhere else: at the top left corner of the thing's picture, or after the name where there is no picture (a page's skill, a field's crop), and at that corner of the window of a tool or of any of a kind. It is on every recipe's sheet, gathering card, thing in the bank and pantry, offer, piece of gear, tool, thing to upgrade, building, animal, creature, place, casket and tree. A picture too small for it (a crop, an ore, a tree in a list, a characteristic) is the button itself and lights under the mouse. "Almanac" is its hint. What makes a thing opens the thing's page, other work its own. A dish not discovered has none. The material in Needs still leads to where it is had. From a page of the game the trail begins with that page: a click on it, or Back, shows it as it was, the same recipe open, the search and the scrolling kept, and a window open again; work goes on (`Intent::Almanac`) |
| **Settings** | the volumes, fullscreen, less movement, the guide, toast kinds, save export and import, the credits, the version (no keys: §5) |

## 4. Feedback

- **Gain pop-ups**: "+0.012345" rises over the running card on every attempt
  (Wurm's feel); a whole number crossed gets a short flash in the sidebar and
  a toast.
- **A rare find** is a card over the page's head: the thing large in its rim, its
  name, what it does, **See it** and, for a material, **Use it**. A click closes
  it; else it leaves 20 seconds after the mouse next moves. A Masterwork or a
  Fabled one is a sheet of vellum that stays until closed. They come one at a
  time. The "Rare finds" switch in Settings hides the Rare ones. The away report
  starts its items with what was found, and when. What only goblin camps give has
  such a card too.
- **A great beast beaten** is a sheet of vellum before all other news: its picture,
  what it paid, what it left, and what the first win gives for good. The away report
  has it first of what was found.
- **Rare material on the workbench**: where one is held that goes in the recipe,
  the strap beside Start has a tray for each kind and says what a click uses, by name
  where there is one alone. A click adds one, past the most none; then beside them the odds,
  what they teach and the quality they add. Only **Make 1** takes them. **Use it** in the bank lists the recipes it goes in.
- **"Why is it this?"**: hover any number for its breakdown: base, each
  bonus, where it came from. Built for the skill gained (ticket 0693): the pointer on the
  skill of a page's head opens a slip with a line for the meal, Rested and each thing at
  home or worn that adds to it, and what they come to together. Lessons are of the one
  skill, the rest the same for all, at work and in fights.
- **Stops are explained**: when the action stops, the header says why ("out
  of iron ore", "bank full", "no hammer") and the Log keeps it. A click on it
  goes to where what ran out is had.
- **What is needed leads to where it is had** (ticket 0615). Every material, tool,
  station, cure or level a page asks for is a link, with one look: its icon in a tray,
  empty and marked while there is too little of it, its name, how many are held of how
  many, and the small arrow. For a road and a building, which take their material a load or a piece at a time,
  too little is less than the next one takes. It leads there when enough is held too. The line that
  says why something can't be done is a link as well, and the hint row names the page.
  What the player came for is picked there, or lit in the grid until the next click.
  A notice of what ran out leads there too (its second line names the page), and so do the
  away report's lines on a station that ran out. Who has nothing to eat or to fight with is led to
  some. What would help against a great beast is a link too, gear to the best of its kind
  that can be made now. On a sheet with little room a need is one line. Code:
  `pages/need.rs`, `skin/need.rs`; no page paints its own.
- **What is in use is told of** (tickets 0651 to 0653). The game picks the best tool,
  clothes, bow, arrows, bed, home things and cures by itself, so it always says which.
  A rare home thing's sheet says how much quality it counts for more, and what it gives with that. There
  is one answer (`rules::in_use`) and one set of words and one sign, a check (`pages/in_use.rs`);
  no page works it out.
  - **At the head of a page of work** stands the tool of the work under the pointer, the one
    running or the one picked: its icon, name and quality. Its hint says what it adds and its
    wear, and a click shows it on its page. With none owned the same place says which is
    needed and leads to its source.
    With two to pick from, the click opens **the list of tools held** instead (tickets 0667 and 0668), the same
    widget as the list of what may be used: best first, each with its quality, what its metal gives
    and its wear, the one in use with the check. **Two buttons on top say whose work a pick is for**,
    the one that holds lit: "Only for Carpentry", and "For all work", which names the skills,
    of more than two the first and how many more. From a skill's page it begins with the skill's, where others use the tool too; from the Tools page's "All
    work" and from the bank with all. One click picks, with no question; "Best one" gives the choice
    back. A pick for all work clears every skill's own, and a red line says whose. **Use for all
    work** in the bank picks with one click, but opens the window where a skill has its own pick. A pick with none
    left says "None held" and where it is had. The Tools page opens the same window. Code: `pages/tool_pick.rs`.
  - **When a better one takes over** one notice says so, in the Log and the away report too:
    "You now use Hatchet 24.10 instead of Stone hatchet 5.00". A click shows it. Nothing is
    said of the first of its kind, of the steps of upgrading the one in use, or of one that takes over
    because the other wore down. Arrows and cures are told of the first time there are any.
    A bow is used in fights only while there are arrows for it; for hunting it is a tool like any other.
  - **In the bank** what is in use has the check on its tile, and its sheet says what for. A
    spare's sheet names the one that is used instead, a click away. The Upgrade tab and the
    Gear, Arms and Tools pages have the same check and words.
  - Armor, jewelry, and a weapon or shield in hand are the player's choice: a spare's sheet
    says what is worn, not that it is better.
- **The report of a time away** (ticket 0680) shows two rows of its lists at least: the lines of a
  long summary that find no room above them come after them, in the same scroll.
- **A need of any of a kind opens a list** (ticket 0661): everything that fits, each with its
  picture, its name, how many are held and where it is had (a link), its
  quality, a switch and **Only this**, which switches it on and all others off in one go: work
  under way never finds everything off.
  While there is too little of it and nothing is switched off that would help, a click
  goes to where it is had instead, as for any other need. What is held comes first. A dish nobody has found is left out. A kind with one thing alone has no
  list. The need says what is used next, and has a small sieve on its tray once the player chose.
  Code: `pages/allow.rs`. The test `every_need_by_a_tag_opens_a_list_of_all_that_fits` goes over the content.
- **Where a thing is had** (ticket 0616) is decided in one place, `pages/source.rs`.
  In this order: a shop that gives it for nothing; open work done for it, the one that
  gives most an hour first; a crop or a tree; a walk or a cast that often finds it; a shop that
  sells it; a foe that often drops it; then any of these that waits for a level, the lowest
  first; and only when nothing else gives it, what turns it up by chance. A thing one
  success in ten brings, or fewer, is a chance find. A page with a padlock is never named
  while an open one gives the thing, and what needs a station built first comes after what only
  waits for a level. Of a kind ("any log") the plainest is
  meant, where it can be had now.
- **What asks first** (ticket 0617): only what loses something for good that a slip could
  cost (`shell/asks.rs`, where every command has its line): a meal or a draught another takes
  the place of, the wishbone, a rare thing, the only tool of its kind or anything in use sold (of a stack at home, only where home gives less without it), what has grown on a plot, an animal, what is thrown away from the hold,
  a load that has been in its station for a minute or more (ticket 0646: its time is lost). A save
  imported over a game asks too, but not over one played for under a minute. All
  else is done at once. What is free is taken with one click, and what costs has its price
  on the picker.
- **What was put away can be had again** (ticket 0618, `shell/again.rs`): the guide by its
  switch in Settings, at the goal the player has reached (a line in its place says so
  when it is closed); notices, finds and beasts beaten in the Log; the last time away by the Log's
  button; a pet on the Collection page.
- **The away card** (`actions-and-time.md` §7).

### The picture in the window

Ticket 0640. The picture fills the window, the whole screen or the page's frame, with a
border only where the shape is another: never more than a tenth of the room is left
empty in the direction it fits, at any size and any zoom of a browser. Where a whole number
of times is that close, it is taken, as every pixel is then the same size. Settings has
"Fill the window": off, every pixel is always the same size, with a border as wide as it
takes.

### Room for words

Ticket 0611. No word or price leaves its box or covers its neighbor, on any page.

- What takes how much room is measured in one place (`skin/measure.rs`), and the kit's
  buttons, facts, prices, straps and menus ask it. A label too long for its button is
  written smaller; its price goes under it; only then is it cut with an ellipsis.
  Buttons in a row go on a second line. The buttons of one list are written alike.
- A page draws its words with the kit and none by itself, which a test holds it to.
- Nothing on a page lies across the seam at its sides and its foot.
- No word of the game is cut short. Only in a list of recipes may a long name be, as the
  hint of its row says it whole.
- The test `tests/it/fits.rs` looks at every picture of the gallery's list, and at
  every page and tab of a world that has everything with its things picked: as they
  are, with the longest name of its kind on everything and the dearest prices, and
  with nothing in the bank. A
  new page or window is added to `scripts/gallery.sh`; a new kind of window without a
  picture there doesn't build.
- The console is 1280 by 720 pixels in every window and is only shown larger or smaller, so
  one layout is all there is to look at.

### Lists

Ticket 0612. A list never leaves rows out without a word. It scrolls; or it says how
many more there are, and a click brings the next ones in (`view/wheel.rs`). The sheet
beside a page's list scrolls by itself, with the wheel over it. A place in the code
where a list may end early says why nothing is lost by it, or a test fails.

### What concerns two things

Ticket 0613. An action between two things (a pair of animals, an animal and the pen
it moves to, a thing and what makes it rarer) can be begun from either of them, or
the one it can't be begun from says where it is. A page that has all an action takes
says that it can be done; one that lacks something says what.

## 5. Controls

Decided: 2026-12-20 · Source: ticket 0010 · Nick's words above (*On
controls*). Technical shape:
[ADR-0011](../adr/0011-mouse-only-no-keyboard-shortcuts.md).

- **Mouse only.** Every control is something to click on screen: sidebar
  rows, cards, buttons, tabs, bank slots, a close mark on every modal, and
  a **Menu** button in the header (pause, back to the title; Settings is
  the sidebar row, Quit is on the title where the platform allows it).
- **Scroll** with the mouse wheel, or the scroll bar beside every list and
  grid.
- Right-click on an item opens its menu; shift-click acts on many (not
  built yet); hover shows a number's breakdown (built for the skill gained).
- **A click ends where it changes what is on screen** (ticket 0641). After another
  screen, window, page, tab, menu or list came up, the pointer points at nothing until it
  moves, so no hint speaks of what happens to lie there. A second press on the same spot
  within half a second does nothing, unless the same thing is still there: a row of the
  sidebar, the header or the tab clicked. The same holds within a page, where a click
  shows another recipe or takes a button away and something else lies there now. A press begun before a window came up by itself is
  no click on it.
- **The pointer is a hand** over what a click does something on, and an arrow over all
  else, a button that is off too. What is off has no hint that says to click it.
- **No keyboard shortcuts** for any game action, no help row naming keys,
  no keyboard focus or "walk the screen with the arrows".
- The keyboard types text: a search box (the bank's, the pantry's, a long recipe list's, Discover's) and
  a name box.
- **An amount can be typed** (Nick, 2026-12-27; ticket 0739). Wherever buttons set a number, the number is a field:
  how many bundles to make, sell or break up, how many to buy, the quality of Auto-Sell and the one Select cuts at.
  A click marks all of it, and the first digit takes its place. Only digits count, it stays within 0 and the most
  there can be. Enter or a click elsewhere ends the typing and does nothing else; a field left empty keeps the
  number it had (ticket 0773). With 0, or nothing typed yet, the
  button that would do it is dimmed; for Auto-Sell 0 is Off. The buttons beside it go on from what was typed.

*Superseded 2026-12-20 (ticket 0010):* "Mouse first; every click also has
a keyboard path (and later a controller path)", and the help row naming
keys from the player's keymap.

## 6. What we keep from Melvor, and what we change

| Melvor | Ours |
|---|---|
| Left skill sidebar with levels | Same idea; our 8 groups and order; level as a decimal with a fractional bar; no `42 / 99` pill |
| Action cards with interval and XP | Cards lead with **success chance, QL range and Skill / hr**, plus items per hour |
| Two-column artisan panel | Workbench detail leads with the **QL story**; an Upgrade tab |
| Mastery level and pool bar | **Familiarity** per action, never spent, no pool, no checkpoints |
| HP bar, eat food in combat | **Wounds** by kind, healing covers, retreat line; a meal is a bonus |
| Slate blue dashboard, rounded cards | Soot and bark sidebar, **parchment** panels, square iron frames |
| "Welcome Back!" modal | "While you were away" card with *why it stopped* |
| Modifier list | A breakdown on **every** number |
| No action queue | **Work orders** (planned, not built) |
| Bank slots, sell modes | Slots, sell worse; planned: built storage, own tabs, placeholders, split by QL |

Never used: Melvor's names (Mastery Pool, Township, Astrology, Slayer,
Golbin...), icons, sounds, layouts copied one-to-one, or its colours.

## Where this came from

the agent's Melvor Idle UX notes (screen anatomy, what players love and hate, trade
dress to avoid), the agent's itch.io art notes (owned packs and the sale),
the architecture's shell layout. Look and words are ours.

# Stations, fires and what burns by itself

Status: Proposed by the agent, 2026-12-22 (tickets 0335 to 0339); Nick to confirm

Where the numbers live: `projects.ron`, `tuning/fires.ron` and the private
`projects/fires_stations.ron`. The questions are in
[`open-questions.md`](open-questions.md), Q22 to Q26.

## 1. Nobody is blocked

The campfire, the forge, the anvil and the charcoal yard stand from the start.
Cooking needs nothing else, and smithing needs only a log for its fire (§3). A
better station or a better fuel only adds. The one thing that needs a building
is firing pottery, and the pit kiln takes minutes.

## 2. Building

- Each grade of a station is a project of its own on Masonry's **Stations** tab
  and on the **Homestead** page, built a step at a time. A miss costs the time
  and no material.
- Building is an errand: when the station is finished, or the material runs
  out, the character goes back to the work before.
- What was laid of a lower grade comes back when a better one is finished.
- The old grade works until the new one is finished. A grade may be skipped;
  only the Masonry level counts. The same grade may be built again, and the
  better quality of the two is kept.
- A station's quality is the average of its steps. What it gives counts from
  half, at the worst, to all of the number below at quality 100. A recipe says it after the
  station's name: "Stone forge (2% faster, +0.5 skill)".

| Station | Grade | Masonry | Steps | A step takes | Gives at quality 100 |
| --- | --- | --- | --- | --- | --- |
| Campfire | campfire 1 | given | - | - | fire up to 8% |
| Stone hearth | campfire 2 | 8 | 16 x 12 s | 2 stone block, 1 daub | 4% faster, +0.5 skill, fire up to 10% |
| Brick hearth | campfire 3 | 28 | 30 x 18 s | 6 brick, 1 lime mortar | 8% faster, +1 skill, fire up to 13% |
| Tiled hearth | campfire 4 | 52 | 60 x 24 s | 4 brick, 4 glazed tile, 2 lime mortar | 12% faster, +2 skill, fire up to 16% |
| Marble hearth | campfire 5 | 78 | 120 x 30 s | 2 marble block, 4 glazed tile, 2 lime mortar | 16% faster, +3 skill, fire up to 20% |
| Small forge | forge 1 | given | - | - | fire up to 8% |
| Stone forge | forge 2 | 15 | 20 x 15 s | 3 stone block, 2 daub | 4% faster, +1 skill, fire up to 10% |
| Brick forge | forge 3 | 35 | 36 x 20 s | 8 brick, 2 lime mortar | 8% faster, +2 skill, fire up to 13% |
| Great forge | forge 4 | 60 | 80 x 28 s | 6 firebrick, 2 lime mortar, 1 lump iron | 12% faster, +3 skill, fire up to 16% |
| Master forge | forge 5 | 85 | 150 x 36 s | 8 firebrick, 2 sandstone block, 3 lime mortar | 16% faster, +4 skill, fire up to 20% |
| Pit kiln | kiln 1 | 1 | 8 x 10 s | 3 rock shard, 1 daub | a load of 40 |
| Stone kiln | kiln 2 | 18 | 24 x 15 s | 3 stone block, 2 daub | +1 skill, a load of 80 |
| Brick kiln | kiln 3 | 40 | 40 x 22 s | 8 brick, 2 lime mortar | +2 skill, a load of 140 |
| Domed kiln | kiln 4 | 64 | 90 x 30 s | 6 firebrick, 1 arch stone, 2 lime mortar | +4 skill, a load of 220 |
| Clay oven | oven 1 | 5 | 10 x 12 s | 3 rock shard, 3 daub | 4% faster, 4% one more, fire up to 8% |
| Stone oven | oven 2 | 22 | 24 x 16 s | 3 stone block, 3 daub | 8% faster, 8% one more, fire up to 12% |
| Brick oven | oven 3 | 44 | 40 x 22 s | 8 brick, 2 lime mortar | 12% faster, 12% one more, fire up to 16% |
| Vaulted oven | oven 4 | 68 | 90 x 30 s | 5 firebrick, 2 arch stone, 2 lime mortar | 16% faster, 16% one more, fire up to 20% |
| Clay smelter | smelter 1 | 12 | 16 x 14 s | 4 rock shard, 4 daub | 4% faster, 4% one more, fire up to 10% |
| Stone smelter | smelter 2 | 30 | 30 x 18 s | 4 stone block, 1 lime mortar | 8% faster, 8% one more, fire up to 13% |
| Brick smelter | smelter 3 | 54 | 60 x 25 s | 5 firebrick, 2 lime mortar | 12% faster, 12% one more, fire up to 16% |
| Tall smelter | smelter 4 | 74 | 120 x 32 s | 8 firebrick, 1 arch stone, 3 lime mortar | 16% faster, 16% one more, fire up to 20% |
| Charcoal yard | charcoal yard 1 | given | - | - | a load of 20 |
| Turfed yard | charcoal yard 2 | 18 | 12 x 15 s | 6 dirt, 2 turf | 2 loads of 30 |
| Walled yard | charcoal yard 3 | 42 | 30 x 20 s | 3 stone block, 2 gravel, 2 turf | 3 loads of 40 |
| Stone store | stone store 1 | 25 | 30 x 20 s | 3 stone block, 1 flagstone, 1 lime mortar | 16 bank slots |
| Slate store | stone store 2 | 48 | 60 x 25 s | 6 brick, 4 roof slate, 2 lime mortar | 32 bank slots |

**Upgrading** (ticket 0746). A station that was built is upgraded where it stands, as a tool is
([`quality.md`](quality.md) §5), and works meanwhile. **Upgrade** on its tray, on Homestead or on the
Stations tab, leads to Masonry's **Upgrade** tab.

- A pass is five steps: cut, trim, lay, dress and smooth. Four use a stone chisel, laying uses a few of the
  station's main material: the first in the table.
- The limit is that of your Masonry. A miss loses its step and its material, and never quality.
- What it gives rises at every 20 quality: the sheet says what the next one gives.
- An upgrade opens at the level its grade is built at, and has a padlock before.
- The campfire, small forge and charcoal yard given at the start have no quality: they aren't upgraded.
- The same grade can still be built again. For the same quality that takes more material than upgrading.
- The quality of the pit kiln, the yards and the stores changes nothing, and the sheet says so.

Measured from the quality it is built at to the best the skill allows, materials and tools about as good
(`crates/game/tests/upgrade_stations.rs`):

| Forge | Masonry | Quality | Main material, against building it | Time, building / upgrading |
| --- | --- | --- | --- | --- |
| Stone | 15 | 13 to 33 | 0.6 times | 9 min / 47 min |
| Stone | 35 | 30 to 54 | 1.6 times | 4 min / 1 h 46 |
| Brick | 35 | 30 to 54 | 0.7 times | 17 min / 1 h 46 |
| Brick | 55 | 48 to 72 | 1.8 times | 9 min / 4 h 01 |
| Great | 60 | 52 to 76 | 1.3 times | 36 min / 4 h 36 |
| Great | 80 | 70 to 91 | 2.5 times | 19 min / 6 h 48 |
| Master | 85 | 74 to 94 | 1.5 times | 56 min / 6 h 19 |

The best of a grade never gives more than the next grade as it is built at the same Masonry (a test).

"Faster" is more jobs an hour, and never more skill an hour. "One more" is a
chance that a job makes one more of what stacks. The work of Cooking's Baking tab is
done at the campfire or the oven, and ore is smelted at the forge or the smelter: at whichever of the two
brings the most an hour as it stands, its fire counted. Building one only adds.

## 3. Fires

- The campfire, the forge, the oven and the smelter have a hearth. The player
  picks a fuel for each. At the campfire, the oven and the smelter also none,
  which is how they start.
- **Work at the forge needs its fire** (decided, ticket 0730). By itself it burns
  any log. A better fuel burns only when picked, and any log takes over when it
  runs out. With no log either the work stops, "out of fuel". A log switched off
  as "any fuel" or as "any log" doesn't burn, unless it is picked for the forge.
- The fuel is a line of the recipe's needs: what burns, how much of it there is
  and how long one lasts. A click opens the choice. When it runs out is counted
  in "Runs out in".
- Smelting and upgrading at the forge take fuel in their recipe and steps, and
  need no second one. A fuel picked for the forge still makes them faster.
- A fire burns only while the character works at it, live or away, a piece at a
  time, the plainest first. It is never wasted, and never takes what the work
  itself needs.
- While it burns, work there is faster by the fuel's heat, or by the most the
  station's grade can use.
- Better quality and a higher Firemaking make a piece last longer: from half
  the time at quality 0 to one and a half at 100, and up to twice at
  Firemaking 100.
- With none left the fire goes out and says so once. The work goes on, but at the
  forge as above. It lights again when there is more of that fuel.
- Work by a fire teaches Firemaking a tenth of what it teaches.

| Fuel | Heat | A piece of quality 50 lasts |
| --- | --- | --- |
| Any log, tar, pine resin, tallow, nut oil | 4% | 4 min |
| Peat | 7% | 8 min |
| Briquette | 9% | 14 min |
| Charcoal | 10% | 8 min |
| Pit coal | 11% | 12 min |
| Hard charcoal | 13% | 12 min |
| White charcoal | 20% | 15 min |

**As "any fuel" of a recipe** logs, peat and pit coal are on at first. Charcoal, hard and white
charcoal, briquettes, tar, pine resin, tallow and nut oil are off until the player switches
them on ([`quality.md`](quality.md) §4), so smelting never uses them up by accident. Kindling
and pitch are no fuel: one log makes three kindling, and tar and a log make more pitch than they
are, so fuel would come out of fuel. A test looks for that in every recipe.

A hearth's own fuel is a choice apart. Its line says so when the player switched that fuel off for recipes.

## 4. Loads

- The kiln fires clay ware and the charcoal yard burns wood by themselves,
  beside whatever the character does, live or away. A load takes 1 to 10 hours,
  however full it is.
- **Nothing cracks and nothing is lost.** A bad firing comes out at half its
  quality.
- A load goes in again by itself with what is held; a switch turns that off.
  What doesn't stack, a cooking pot, is fired one at a time and once.
- What has no room in the bank waits in the station, and one that has nothing
  left to load stands empty. Each says so once, and in the away report.
- Taking a load out early gives everything back.
- A load teaches a little, once, when it is done.

## 5. The skills

| Skill | Opens | What it is for |
| --- | --- | --- |
| Firemaking | Woodcutting 6 | kindling, ash, tallow, candles, torches, lanterns; charcoal by hand from Woodcutting 7, tar, pitch, and the piles; fuel lasts longer |
| Pottery | Digging 3 | bricks, tiles, lamps; bowls, jars, jugs and crucibles, which make other work better and are never used up; plates, a teapot and vases for home: shaped by hand, then fired |
| Masonry | Digging 5 | daub and mortar, the stations, and things of stone and brick to sell; its Stone cutting tab, from Mining 7, has blocks, flagstones, slates and carved marble |

Cutting stone and building with it train one skill (ticket 0696).

Clay ware is a trade that upgrades: it is pared, smoothed and fired again
([`quality.md`](quality.md) §5).

## 6. The yard

**A thing that is built is seen.** The head of the Homestead page is the yard,
and whatever is built stands there.

- **What stands**: the house; every station in the look of its grade; the shed,
  the stores and the boats; the best thing of each spot at home, in the house or
  before it, and the bed: the plates on their shelf, the teapot under them, the vase with
  its flowers before the door; every chest that counts, eight at most; the plots with what
  grows on them; the pens, one more with each that is laid out, with some of their
  animals; the pets that came and the beast that goes along.
- **An animal** has the picture of its kind, coat, sex and age.
- **A new yard** has the house and the stations given at the start. What isn't
  begun has no mark in it: its place is plain ground, and the list on the left
  says what can be built.
- **While it is built** it has a scaffold, and its courses rise from the ground.
  Where a plainer grade stands, that one stays inside the scaffold.
- **Once it is built** it drops into place in a puff of dust. Built while the
  player looked elsewhere, it does so when the page is opened; built while the
  player was away, once the report is closed. A grade built again for quality does
  it too.
- **Fire**: coals glow once a fuel is picked, and it burns with smoke while the
  fire is lit. The kiln burns and the charcoal yard smokes while something is in
  them, the tanning pits hold hides and the jars are full.
- **The seasons** change the land, the trees and the roof.
- **The pointer** on a thing lights it and says its name and one line. A click on
  a station or a project picks its tray. A click on a plot or a pen opens its
  page, on a thing at home the page it is made on, on a pet the pets.

The rule for new content: a project, a home thing, a plot or a pen that is added
needs its picture in the yard. The test
`everything_that_can_be_built_stands_in_the_yard` goes over all of the content and
names each that has none. `one_more_of_a_kind_changes_the_yard` builds every pen and
every chest in turn: the second of a kind has to show as well as the first. A thing left out on purpose goes on that test's list
with the reason. `everything_in_a_full_yard_can_be_pointed_at` fails when one
thing stands wholly behind others, and `half_of_each_thing_is_in_sight_in_a_full_yard`
(ticket 0648) when less than half of one is in sight, whichever grade it and the others
are. The hearth stands beside the house for that, not before it.

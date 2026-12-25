# Farming: fields, the garden, seed and soil

Status: first version built by the agent, 2026-12-23 (tickets 0350 and 0351);
seasons and crop rotation, which Nick asked for on 2026-12-24, in ticket 0352.
Everything here is a default of the agent's and Nick's to change; the questions
are in §8. Every number is in `private/files/content/crops.ron` and
`tuning/farm.ron`.

## 1. The idea

Crops grow by the time alone, live or away, whatever the character does. A ripe
crop waits and nothing dies, so being away loses nothing. One button does all
that is due and goes back to the work before.

**One skill, Farming**, with two tabs that play differently: a **field** is sown
anew each time, so what goes in next is a choice each time; a **garden** bed is
planted once, is picked again and again, and gives more as its plant gets older.
Gardening as a skill of its own would have been the same work under a second name.

## 2. Plots

Four fields and two beds at first; ten and six in the end. One more asks for a
level of Farming, coins, planks and nails. The page opens at Foraging 6.

## 3. What is done

| Job | When | Tool |
|---|---|---|
| Tend | 2 to 5 times while a crop grows, evenly parted; what is missed waits, also until the harvest | rake; sickle in the garden |
| Harvest | once it is ripe | the crop's: scythe, sickle, shovel, carving knife or hands |
| Sow | an empty plot with a crop chosen and seed for it | rake |
| Work the soil | nothing else is due | rake; sickle |

- **Do the rounds**: everything due in the fields and the garden once, then the
  work or fight it took the place of goes on. A few minutes.
- **Work the fields**, **Tend the garden**: the same for as long as the player
  likes, with the soil in between. It never runs out.
- A tool only helps: nobody needs one. A miss only takes its time.
- A harvest the bank has no room for stays in its plot, and the rest of the
  round goes on; the round says so at its end. Food takes no room.
- Work without end goes on past such a plot, or one with no seed left, and says so
  once. The away report has both.

## 4. Seed

You sow what you harvest: there are no seed items. A field sown with the same
again keeps back its own seed, at the quality of that harvest, so its line gets
better each time; one with a rotation keeps back seed of each of its crops. The Seed stall sells a first sowing of every crop at quality
20, from the level it is grown at, at twice its value. A rare unit is never sown.
*Buy seed* buys all that a
field's rotation lacks this season, for every field that shares a rotation made by
hand; with too few coins for all of it, what they are sown with next. The sheet
says how much is missing, each step of the rotation is marked for its own, and the
button says what it costs. A field dug up gives its
seed back and goes on with its rotation at the next step, with the seed it kept
for it; one that shares its rotation waits at its step for the others; one with a
crop alone is left empty. A plant dug up waits, as old as it was.

## 5. What a harvest gives

- **How many**: what the crop gives, 10% more for each time it was tended, 0.5%
  for each point of soil, 25% in a field where it follows the family before it on
  the wheel (§7), 15% in season, 15% less out of season (§6). A new garden plant
  gives half, and 10% more each time it was picked, up to one and a half.
- **Its quality**: halfway between the soil and the seed, 2 more for each time it
  was tended, and never above what the skill brings.
- **Soil** starts at 10 and gets better by tending and by working it, up to
  a limit the skill sets, slower the better it is, and by good order (§7). Nothing
  makes it worse than 10. Compost (manure, turf, moss, peat, one
  a time, by a switch) makes that three times as fast.
- Working the soil turns up something small now and then. A lucky job in a plot
  brings one rare unit of what grows there.
- **Its skill** goes by how long the crop grows, a little; an old crop teaches as
  much as one 4 levels below the skill, so that a rotation costs little. One that
  is ripe in less than 4 hours, the onion, teaches that much less: looking in
  every two hours pays no more with it than with a new crop.

## 6. The year

**A year is 28 days**: spring, summer, fall and winter, seven days each. A new
game, and a save from before, start on the first day of spring.

**The date is the game's own.** It moves with the time that is played, live or
away. Time away past the cap (12 hours and more) isn't played, but the date moves
by it too, so the seasons follow the real days. The rules never read a clock: they
are told how long the player was away. A computer's clock set forward therefore
moves the date and gives nothing else, and setting it back gives nothing.

**Every crop has one to three seasons.**

- In season a crop gives 15% more.
- Sown out of season it grows 20% longer and gives 15% less. The page says so
  before it is sown.
- What grows keeps the pace it was sown at. A season that turns changes nothing
  that is in the ground, and nothing ever dies.
- The beds follow the same rule each time they are picked. A plant that stays
  loses neither age nor quality by a season.

In every season each family of field crops has some to grow from Farming 17, no
farmer is ever left with only old crops. Whatever a cook's dishes take is in
season, sold or found wild, in every season and at every level. Foraging and wild
trees know no seasons.

One notice says that a season turned; the away report has it when it turned
meanwhile. The page's picture and the plots show the season.

## 7. Rotation

**The wheel**: beans, leaves and fruit, roots, grains and seeds, and beans again.
The next one goes best after the last. That is the whole rule. The list of crops
says it in a line ("Beans next: 25% more"), and so do a field's harvest
and what is sown there next.

| A harvest | Soil | Harvest |
|---|---|---|
| of the next family on the wheel | 1.5% of the way up to the skill's limit | 25% more |
| of the same family again | 0.5% of the way down to new soil | |
| of any other | | |
| of beans, clover, vetch, alfalfa or lentils | 1.5% up besides | |
| of leaves and fruit, which take most | 0.5% down besides | |

Families: **beans** with the cover crops; **leaves and fruit**, with pumpkins,
cotton and fennel; **roots** with onions and saffron, a bulb; **grains and seeds**,
with flax, mustard and caraway, which are grown for their seed.

**Each field has a rotation**: up to four crops sown in turn.

- **Planned for the player**, as every new field is: the best crop in season of
  each family, in good order, planned anew at each sowing and when the season
  turns. The best is what half a day of a crop is worth to someone who looks in
  twice a day. All it asks is a click on *Buy seed* when a new crop comes in.
  With seed of none of them, the best crop of any family that there is seed for is
  sown, in season first: a planned field is only empty when there is no seed at all.
- **By hand**: a click on one of the four changes it, and the field is the
  player's own until *Plan it for me* is clicked. The field goes on with the
  crop that follows what grows there on the wheel, else with the next one in its row.
  When a crop is out of season, or
  its seed is gone, the best of its family that is in season and that there is
  seed for goes in its place; without one, the planned crop, slower, or another of
  its family; without seed of any, the next in the rotation. What goes in its place
  counts as the step that was due, and a notice says so. So work never stops
  while there is seed for something.
- **In all fields** (ticket 0610): a rotation made by hand and given to every field
  starts at one step in all of them, and they go on together, whatever seed runs
  out. A field given the same rotation by itself joins the others at their step, and
  so does a field made once every field has one rotation, or one crop, given by hand
  (ticket 0645). An empty field is sown at once and one where something grows after its
  harvest, so an empty one takes the step before: from the next harvest on all are sown
  alike, whatever stood in them. The
  fields of a save from before, which drifted apart, are put at the step of the first
  of them when it is loaded. The button is there again when one of them got out of
  step. *Plan it for me* may give each field its own.
- **One crop alone** is sown as chosen, in season or not.

An order given to several things at once does the same to all of them, and the page
says what is short. Those there are: a crop for all fields or all beds, a rotation
for all fields, and hay for all troughs ([`ranch.md`](ranch.md) §3).

## 8. Crops

31 in the fields and 18 in the garden, a new one about every second level from 1
to 88. Six came with rotation: clover, vetch and alfalfa, which are hay for the
ranch; lettuce, kale and lentils, which go in any dish that takes a vegetable. The
others were chosen by what the recipes ask for most: onion, potato, garlic,
saffron, barley, carrot, rosemary, parsley. Six things only the trader had come
from here too: lemons, pepper and cinnamon; sugar from sugar beets, raisins from
grapes; ginger. Growing takes 2 hours (onions) to a day (cinnamon). At a level the best crops of the families are worth about the
same to someone who looks in twice a day, so good order costs little.

**What was changed in the old crops.** For that, 21 of the 25 old field crops got
another growing time, harvest or both, mostly more of the ones that were worth
little. One crop kept in every field for a year, never minding the seasons, by
someone who looks in twice a day, against the farm before:

| Crop, and the Farming at the start | Money |
|---|---|
| Barley, 1 | +37% |
| Potato, 5 | +35% |
| Wheat, 20 | +67% |
| Garlic, 25 | +102% |
| Pea, 45 | +110% |
| Pumpkin, 45 | +150% |
| Leek, 47 | -7% |
| Parsnip, 54 and 65 | -6% and -7% |
| Sugar beet, 65 | -6% |
| Horseradish, 73 | +53% |
| Fennel, 80 | -9% |
| Saffron, 88 | +25% |

Old crops also teach more than they did: barley for ever from 1 now ends the year
at 58 Farming, not 42. Someone who goes on to better crops ends it within about 2
points of before.

**What it comes to**, measured by bots over a year (`--example farm_year`), against
the farm before there were seasons, for someone who looks in twice a day:

| Farming at the start | One crop everywhere, never minding the year | Planned for the player |
|---|---|---|
| 1 | 89% of the money, 114% of the crops | 104%, 166% |
| 10 | 90%, 118% | 109%, 168% |
| 25 | 89%, 118% | 117%, 159% |
| 45 | 95%, 108% | 140%, 136% |
| 65 | 147%, 117% | 169%, 140% |
| 85 | 108%, 96% | 162%, 176% |

Looking in eight times a day, one crop brings 97 to 171% of the money and planned
112 to 189%. Skill at the end of the year is within about 2 points of before for both.
Someone at the fields day and night has the best soil either way: planned they
bring 94 to 98% of the money and a third more crops, one crop 100% and 104%.
Someone who buys seed once and never again brings as much as one who never changed
crop did before (84 to 183%), far less than one who buys what a new level opens.

Fruit and nut trees are left to an orchard, later: until then they are foraged.

## 9. On the screen

A tile a plot with its crop as it stands now, how long it has left and how often
it was tended; the one picked told of beside them; under it what is due and the
two buttons. The season and how long it goes on stand at the top.

Beside a field stand its crops in turn, each a click to change, with *Plan it for
me*, what the soil will be after this harvest and why, and what is sown next. The
list of crops has each one's seasons, its family and what it does to this soil;
the family that goes next is lit.

The menu's row is marked while something is ripe, a toast says what ripened, and
the away report has a line for it. A crop that opens with a level is named with it.

## 10. Questions for Nick, each with its default

1. One skill for fields and garden? **Yes.**
2. Sow what you harvest, with no seed items? **Yes.**
3. Do ripe fields wait for a click? **Yes.** Working the fields all night harvests
   while away.
4. Does soil ever get worse? **Yes**, by the same family again, never below new
   soil (Nick, 2026-12-24: "logical crop rotation for soil quality").
5. Open at Foraging 6, in the first hour? **Yes**, so that the first night away
   has something growing.
6. Trees with fruit and nuts in an orchard of Forestry's, later? **Yes.**
7. Is a season 7 days long? **Yes**: a year is four weeks, as Nick asked ("probably
   1 real month = 1 in game year").
8. Is a field given one crop alone sown with it out of season? **Yes**: only a
   rotation puts another in its place. So fields planned in older saves stay as
   they were.
9. Do seasons touch foraging and wild trees? **No.**

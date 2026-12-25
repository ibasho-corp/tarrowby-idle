# Farming: fields, the garden, seed and soil

Status: first version built by the agent, 2026-12-23 (tickets 0350 and 0351).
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
better each time. The Seed stall sells a first sowing of every crop at quality
20, from the level it is grown at, at twice its value. A rare unit is never sown.
A field dug up gives its seed back; a plant dug up waits, as old as it was.

## 5. What a harvest gives

- **How many**: what the crop gives, 10% more for each time it was tended, 0.5%
  for each point of soil, and 15% in a field whose last crop was of another
  family (grain, root, onion, green, bean, fiber, spice). A new garden plant
  gives half, and 10% more each time it was picked, up to one and a half.
- **Its quality**: halfway between the soil and the seed, 2 more for each time it
  was tended, and never above what the skill brings.
- **Soil** starts at 10 and only gets better, by tending and by working it, up to
  a limit the skill sets, slower the better it is. Compost (manure, turf, moss, peat, one
  a time, by a switch) makes that three times as fast.
- Working the soil turns up something small now and then. A lucky job in a plot
  brings one rare unit of what grows there.

## 6. Crops

25 in the fields and 18 in the garden, a new one about every second level from 1
to 88. Each is used by a dish or a trade. They were chosen by what the recipes ask
for most: onion, potato, garlic, saffron, barley, carrot, rosemary, parsley. Six
things only the trader had come from here too: lemons, pepper and cinnamon; sugar
from sugar beets, raisins from grapes; ginger. Growing takes 2 hours (onions) to a
day (cinnamon). A crop teaches by how long it grows, since it comes up seldom.

Fruit and nut trees are left to an orchard, later: until then they are foraged.

## 7. On the screen

A tile a plot with its crop as it stands now, how long it has left and how often
it was tended; the one picked told of beside them; under it what is due and the
two buttons. The menu's row is marked while something is ripe, a toast says what
ripened, and the away report has a line for it. A crop that opens with a level is
named with it.

## 8. Questions for Nick, each with its default

1. One skill for fields and garden? **Yes.**
2. Sow what you harvest, with no seed items? **Yes.**
3. Do ripe fields wait for a click? **Yes.** Working the fields all night harvests
   while away.
4. Does soil ever get worse? **No.**
5. Open at Foraging 6, in the first hour? **Yes**, so that the first night away
   has something growing.
6. Trees with fruit and nuts in an orchard of Forestry's, later? **Yes.**

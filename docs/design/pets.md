# Pets

Status: Decided in part, 2026-12-22 (ticket 0235)

Nick decided: one rare pet a skill, on average after 360 hours worked in it,
which is one a month for who fills a 12 hour absence each day, with a chance
from the first hour on; each gives a small lasting bonus. The names, the
animals, the size of the bonus and the page are proposed.

## 1. What a pet is

Every skill with work of its own has one animal. Working in the skill may bring
it, at any moment, at the screen or away. It then stays for good. It can't be
bought, sold, lost or killed.

- **What it gives:** the work of its own skill is **3% faster**; for Fighting,
  the character's swings. That is 3% more jobs an hour, added to every other
  bonus to speed. Skill gained an hour stays the same.
- **Every pet that came helps**, whichever one is shown.
- One pet is shown beside the work. The first to come shows itself; the player
  picks another, or none, on the Collection page.

## 2. When it comes

- In each hour worked in a skill the chance is **1 in 383**, the same in every
  hour. By **1,080 hours** it has come for certain. The average is 360 hours.
- What counts is the time worked in the skill of the job: every attempt, a miss
  too, and the time a worn tool is brought back to its best. A fight counts for
  Fighting. A parent skill or a tool's skill gets nothing from it.
- Food, Rested, tools and characteristics change nothing about it.
- Hours are kept for every skill from the start, so a pet added later counts
  what was worked before.
- Once a skill's pet has come, its further hours bring nothing more.

| Hours worked in the skill | Has its pet |
|---|---|
| 1 | 0.3% |
| 12 | 3.1% |
| 84 (a week of 12 a day) | 20% |
| 265 | 50% |
| 360 (a month) | 61% |
| 720 | 85% |
| 1,080 | 100% |

A player who moves on when a pet comes gets about 12 a year at 12 hours a day;
one who keeps to the same five skills about 4 or 5.

**How it is decided.** Each pet's hour comes from one draw, fixed by the
world's seed and the skill's id. So it is the same live and away and however
time is split, loading a save changes nothing, and a new pet moves no other
luck.

## 3. The pets

A pet is a row of content with its skill's id, and three texts: its name, what
it is, and one plain sentence. A skill that gets its first work needs a row,
three texts and a drawing; a test names any skill without them. A pet is on the
page once its skill has work, so rows can stand before their skill does.

A skill that became part of another shares that one's pet: Firemaking has one
for charcoal too, Smithing for alloys, Cloth tailoring for rope, Farming for
the garden, Carpentry for joinery, Masonry for stone cutting, Foraging for
herbs, Cooking for hot food, bakes, drinks, dairy and the mill, Ranching for the herd, milking and taming,
and Alchemy, Healing and Bowcraft one each. The hours of an old save's skill go
to the one it joined.

A pet that already came by a skill that is no more **stays** (tickets 0673, 0675,
0676, 0696, 0705 and 0714). Its tile is after the others, says which skill it came by, and it can
be shown beside the work. It makes the work its skill joined 3% faster until that
skill's own pet comes, never beside it (Hot food's own became Cooking's); two such
pets of one skill count once. One whose skill was cut gives nothing now.

The whole list, 39 pets, 29 of them for skills with work today, is in the
private files; the public ones hold stand-ins for the skills with public work.

No pet for the parents whose children do the work (Tailoring, Devotion,
Thievery), the tool skills or the arms.

## 4. On screen

- **Collection**, a fixed page under the groups, from the first hour of work
  on (or the first pet or rare find). A notice says so once. Its **Pets** tab
  has a tile for each: the pet, or its shape in shadow with the hours worked so
  far.
- The picked one is told of beside them. One that came: its sentence, what it
  gives, how long it took, **Show it** or **Put away**. One still to come: the
  hours worked, the chance in the next 12 hours of work, when it is certain,
  and a button to its skill's page.
- Its **Finds** tab shows once something rare was found: every thing that came
  rare or better, the best first, with how often in each tier.
- The colors of the animals are in the ranch's herd book (`ranch.md` §5).
- **Beside the work:** the pet shown stands in every page's painted place. It
  breathes, blinks and looks around while work runs, and sleeps while nothing
  does. A click on it opens its place on the page.
- **When one comes:** a card, "A pet has joined you", after the away report if
  there is one. Work goes on. The report and the Log have a line for it.

## 5. Later

More than one pet in view, names given by the player, a sound for each, pets
for the Thievery skills, a second kind that great beasts leave.

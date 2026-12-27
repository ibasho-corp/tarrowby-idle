# The ranch: pens, breeding and tamed beasts

Status: first version built by the agent, 2026-12-23 (tickets 0355 and 0356).
Everything here is a default of the agent's and Nick's to change; the questions
are in §10.

## 1. The idea

Animals fill up with eggs, milk and wool while you do anything else, live or
away. A visit takes a minute: do the rounds, fill the troughs, look at who was
born, choose the next pair. The rest of the time the ranch is work like any other.

It is one skill, **Ranching**, on one page with four tabs: Pens, Herd, Milking and
Taming. The page opens at Carpentry 8.

**Nothing is punished.** No animal starves, falls ill, ages, runs off or dies. An
empty trough only ends the bonus. A birth with no room waits. An animal leaves only
when the player sells it, and one that is kept can't be sold.

## 2. Pens

Up to eight, at Ranching 1, 5, 12, 20, 30, 42, 54 and 68, each built at once of
planks, nails and shafts. A pen holds four animals of one kind, or six once it is
made wide for the same again.

| Animal | Ranching | Price, female and male | Gives |
|---|---|---|---|
| Hen | 1 | 4s, 3s | an egg in 45 min |
| Goat | 9 | 18s, 13s | milk in 24 min |
| Goose | 13 | 24s, 18s | a feather in 30 min |
| Sheep | 20 | 36s, 30s | wool in 60 min; a ewe milk in 40 min |
| Cow | 28 | 1g 20s, 1g | milk in 15 min |
| Pig | 33 | 1g 30s, 1g | a truffle in 8 h |
| Horse | 48 | 4g, 3g 50s | nothing: the harness (§7) |
| Bison | 60 | not sold, caught | milk in 12 min, wool in 40 min |

Each of a kind bought makes the next 10% dearer, up to three times. A sale gives back a
part of the price, more for a well-bred animal and for a rare coat, and always the full
sum, however many were sold before. How much is each kind's own: about a quarter for an
average hen or goat as it was bought, less for the kinds that would earn too much (§5).

## 3. An animal

- **Yield**: how much it gives, 0.6 times the table at 0, twice at 100.
- **Fineness**: the best quality what it gives can have:
  25 + 0.6 x fineness + 0.15 x condition.
- **Vigor**: its young are born and grown up to 30% sooner; for a beast, its strength.
- **Condition** falls by one in 96 minutes, never under 40. The care of each kind
  brings it back. Both of a pair need 50.
- A **store** holds 24 hours of what it gives. Fed animals give 50% more. A trough
  takes hay for a day; four kinds of hay last 1, 1.5, 2 and 3 hours. With too little
  hay for all troughs it is shared out so that each lasts as long, and the page says
  how much a full round of them takes (ticket 0610).
- One **trait** in the beginning, up to four at Ranching 30, 60 and 85: Heavy, Fine,
  Deep, Thrifty, Hardy, Early, Fruitful, Steady, Strong, Loyal, and three faults to
  breed out, Light, Greedy and Restless.

## 4. Breeding

A pair is made from its pen, from the female or from the male (ticket 0613): *Pair*
lists all of the other sex, the best first, with what the young may be before it is
made: their numbers, and each coat with its chance (ticket 0612). A pen with both
says that they can be paired, how many young come and in what time; one with one sex
says what it needs. The room there is for young is told before a pair is made, and
how to make more. The guide's last goals are a first pen, a hen and a rooster, and a
pair of them. Each number of a young one is the parents' average and a draw of -5 to +9, and
none passes the limit Ranching sets: 35 at 0, 50 at 20, 75 at 50, 95 at 80. Coats
and traits pass from both parents. A line of hens reaches 50 in about ten days and
75 in a month; cows take two and a half times as long.

**Male and female** are told apart at a glance (ticket 0614): the males of all kinds
have their own build, horns, mane or feathers in every coat, and a small sign of the
sex stands by each animal in the pen, the list and the sheet. Each has a name that
fits it: some of the 108 are for females, some for males, the others for either, and
there are enough for a ranch full of one sex. An animal of an older save whose name
doesn't fit gets another, once.

## 5. Colors

The player reads **color** everywhere (ticket 0672); the code and the ids say coat.

Every kind has four coats. An animal bought or tamed has the first 60 times in 100, then
25, 12 and 3. A young one has its mother's or its father's 45 times in 100 each, else any
by the same chances.

- **Price**: the third coat sells for 40% more, the fourth for twice as much, for every
  kind of the pens. The sale says so. A bought animal costs the same whatever its coat,
  as nobody knows it before.
- **Herd book**: it keeps every coat ever owned. Once a kind has all four, its
  set is complete for good, also when the animals are sold.

| Set | Gives |
|---|---|
| Hens, goats, geese, sheep, cattle, pigs, bison | 3% more of all that kind gives |
| Horses | Woodcutting, mining, digging, farming and roadbuilding 1% faster, with or without a harness |
| Each beast of the den | that beast hits 3% harder |

The **Herd book** opens from the Pens tab, in the pens' place: a row for each kind, the
tamed beasts too, with the best numbers owned, its four colors, the ones never owned in
shadow, how many are missing and what the set gives. A kind never owned has a padlock and
says what opens it. A click on a row shows the pen or den that holds the kind, else it goes to
where one is bought or tamed. The first animal
of each color has a notice, which opens the book at its row, and so has a complete set; the
away report has both. Where a pair is
chosen, every color never owned is named with its chance, and a button opens the book. The
Collection page has nothing of it, and an animal doesn't open that page.

**Breeding is good money** (ticket 0633), on top of whatever else the character does. A perfect
ranch of one kind earns about as much as a second full-time job of the same level, and about twice
that with the rarest coat. A price never falls: the tenth animal sold brings as much as the first,
so a day, a week and a year earn at the same pace. The trader's road raises the price of goods, not of
animals. Buying to sell again never gains, on average and for the rarest coat alone.

A perfect ranch has every pen wide and full, the highest numbers its Ranching allows, the traits
that bring more young and grow them sooner, and every female paired again at once. What the animals
give is not counted. Each kind is measured at the level where it does best against work: hens and
goats at 12, geese and sheep at 20, cows at 30, pigs at 33, horses at 48, bison at 60. Well bred
means all three numbers at 95, the limit of Ranching 80.

| Kind | Share of its price | Plain coat, times a job | Rarest coat, times a job | A female costs | An average one bought sells for | A well-bred one | A well-bred one of the rarest coat |
|---|---|---|---|---|---|---|---|
| Hen | 20% | 0.59 | 1.12 | 4s | 1s 08c | 2s 68c | 5s 36c |
| Goat | 20% | 1.06 | 2.00 | 18s | 4s 85c | 12s 06c | 24s 12c |
| Goose | 5.6% | 0.96 | 1.82 | 24s | 1s 81c | 4s 50c | 9s |
| Sheep | 10% | 0.97 | 1.84 | 36s | 4s 85c | 12s 06c | 24s 12c |
| Cow | 6.8% | 0.98 | 1.85 | 1g 20s | 11s | 27s 33c | 54s 66c |
| Pig | 2.4% | 1.00 | 1.88 | 1g 30s | 4s 20c | 10s 45c | 20s 90c |
| Horse | 5.2% | 0.98 | 1.85 | 4g | 28s 03c | 69s 68c | 1g 39s 36c |
| Bison | 6.2% | 0.97 | 1.84 | not sold | 50s 13c | 1g 24s 62c | 2g 49s 24c |

Hens bring less on purpose: they are the first kind and cost next to nothing. For the others the
share is set so that plain coats earn 0.8 to 1.1 times a job. A ranch played by the rules for two
weeks brings the same within a tenth: a horse ranch 0.90 in each week, a goat ranch 1.02 and 1.07.

`crates/game/tests/coats.rs` holds both bands for every kind, from below and from above: 0.8 to 1.1
for plain coats and 1.5 to 2.1 for the rarest, seven tenths of the lowest for hens. It works the numbers
out and also plays two weeks of each. A new kind that earns too little or too much fails it: set its
`sale`. It also checks that nothing bought sells at a gain, that each coat has a picture, a name
and a price, and each kind a set.

## 6. The rounds

*Do the rounds* walks the pens, about six seconds a store, the fullest first, and
brings in all that holds an hour or more, then goes back to the work or fight it took
the place of. It brings in whatever an animal gives from the day it is owned; milking,
shearing or gathering by hand asks for its own level. What the bank has no room for stays in its store. Milking, shearing and
gathering eggs are work to stay at: each success brings its own few and the fullest
store as well.

## 7. The harness

One grown horse in harness makes woodcutting, mining, digging, farming and
roadbuilding 2% faster, and up to 8% by its vigor; 10% with Steady.

## 8. Taming

Each success wins one **trust**; when it is full an animal comes home. Trust is never
lost. With no room it waits, and the card says so. Wild goats, horses and bison go to
a pen, beasts to the **den** (three places, six at Ranching 60).

| Beast | Ranching | Trust | Hits every | Damage |
|---|---|---|---|---|
| Stray dog | 3 | 120 | 3.0 s | 0.25-0.7 |
| Fox | 18 | 260 | 2.0 s | 0.2-0.55 |
| Wild boar | 27 | 320 | 3.4 s | 0.55-1.35 |
| Black wolf | 36 | 400 | 2.6 s | 0.55-1.4 |
| Cougar | 54 | 560 | 2.6 s | 0.8-1.9 |
| Brown bear | 65 | 640 | 3.8 s | 1.4-3.1 |
| Crocodile | 80 | 800 | 4.0 s | 1.9-4.1 |

One beast goes along to every fight. Nothing hurts it. It adds 18% to 24% of what the
character deals at the same level, and half as much again with a full **bond**, which
grows with its strikes (90 hours of fighting for all of it). Its strikes train
Ranching a little.

## 9. What uses it

Eggs and milk go to the kitchen, wool to Cloth tailoring, feathers to Bowcraft,
truffles to the kitchen or the Trader, manure to the fields as compost.

## 10. Questions for Nick (built as the default)

1. Does an animal ever go to the butcher? **No.** Meat stays with the hunt.
2. What happens to animals that aren't fed? **Nothing bad.**
3. Is one skill right for pens, milking and taming? **Yes.**
4. Can a tamed beast be hurt? **No.**
5. Who names the animals? **The game**, renaming later.

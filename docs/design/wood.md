# Wood: woods, the grove, furniture, boats and bows

Status: first version built by the agent, 2026-12-23 (tickets 0325, 0326, 0328,
0329). Everything here is a default of the agent's and Nick's to change; the
questions are in §8.

## 1. The idea

What grows wild is endless and plain. What you plant and build yourself is
better, and it waits for you.

## 2. Woods

Twelve woods, one after another from Woodcutting 0 to 89: birch, pine, linden,
oak, ash, alder, hornbeam, walnut, cedar, yew, lanternwood, stillwood. A later
wood is slower, worth more and has a higher best quality (40 for birch, 85 for
stillwood). One log in 33 to 50 brings a **cutting** to plant. The five dearest
woods are used only where a recipe names them.

**Forestry's** plain work is on the *Woodland* tab: hazel rods, pine resin,
linden bast, oak bark, birch sap, oak galls, mistletoe, lantern sap, stillwood
cones.

## 3. The grove

- Four places, and one more at each ten levels of Forestry to 80: twelve.
- The player chooses the wood of a place, and whether its trees are felled grown, old
  or, from Forestry 92, ancient. Until then the place shows that with a padlock. *Tend the grove* fells what is ready, plants again and tends the
  rest, then goes back to the work or fight it took the place of.
- A tree is a sapling, young, grown (4 hours for birch, a day for stillwood) and,
  after three times that, old. It is tended once in each of its first three ages;
  one missed is made up later. From Forestry 92 a tree left standing is **ancient** after six
  times that (ticket 0791): a day for birch, six for stillwood. It is tended a fourth time
  while it is old. Below 92 an old tree stays old. Nothing dies, and a tree that is ready waits.
- Planted wood is 10 quality better than the skill gives and old wood 20, whatever
  the wild limit. An old tree tended three times gives **heartwood**, which the
  best bows, furniture and ships need and nothing else gives.
- **Clear heartwood** (tickets 0783 and 0791). Only an ancient tree tended four times may give
  one: with it in the place of one log or plank, a single thing made of wood is Rare for
  certain, now and then better. The chance is the tree's age when it is ancient, of 288 hours
  [tune]: 8% for birch, 50% for stillwood, so that every wood brings as many. Twelve places of
  ancient trees bring about one a day. Waiting longer doesn't raise the chance.
- An ancient tree gives 20 logs more than an old one, and as many cuttings and as much
  heartwood. It stands twice as long, so a place brings about two thirds of the logs an hour.
- A place whose tree is felled old or ancient says what it gives, or how often the tree must
  be tended for it.

## 4. Furniture

Carpentry makes things that help at home for as long as they are
owned. Of each kind the best one counts, more with its quality; Upgrade raises it.

| Kind | Things | At quality 100 | A Fabled one at 100 |
|---|---|---|---|
| Seat | stool, chair, carved cabinet | 0.5, 1, 2 points more success in making | 0.65, 1.3, 2.6 |
| Table | side table, long table | the kitchen 3%, 6% faster | 3.9%, 7.8% |
| Bench | workbench | crafts 4% faster | 5.2% |
| Rack | tool rack | gathering 3% faster | 3.9% |
| Post | training post | 4% more damage | 5.2% |
| Cart | handcart, wagon | 3%, 6% chance of double when gathering | 3.9%, 7.8% |
| Clock | longcase clock | 50 minutes more offline progress | 65 minutes |
| Chest | oak chest, cedar chest | 4, 8 bank slots each; the best eight count | the same |

Each whole ten of quality counts once, and a Rare, Masterwork or Fabled thing counts
one, two or three times more (ticket 0692). So thirteen times is the most, for
everything that helps at home ([`quality.md`](quality.md) §7). Of a stack the best
one counts, and one poorer more never lowers it (ticket 0702). A chest's slots don't
depend on its quality or its rarity. No work is surer than 99%, nor brings double
more often than half the time, whatever is owned.

The furniture has a tab of its own, Joinery, from Carpentry 8 on. It is the same
skill (Nick, 2026-12-25, ticket 0673): the one ladder has something new in one tab
or the other every few levels.

Furniture sells for little: it is made to be kept, and upgrading it to sell must
not beat a trade. Ladders, gates, trusses, barrels, casks and doors are made to be
sold.

## 5. Projects

A project is built piece by piece from its parts, in order. A miss uses nothing
up, and work can stop and go on. The **shed** (Carpentry 14) adds 16 bank slots.
Four **boats**: punt (Boatbuilding 2), skiff (24), lugger (48) and coaster (74).
Each makes fishing up to 3% faster and opens two places:

| Boat | Places |
|---|---|
| Punt | Sedge islands (Fishing 22), River isle (Foraging 24) |
| Skiff | Outer rocks (Fishing 40), Shingle spit (Digging 44) |
| Lugger | Herring ground (Fishing 60), Far island (Foraging 62) |
| Coaster | The drop-off (Fishing 82), Drift bay (Woodcutting 83) |

## 6. Bows, arrows and Archery

- Bowcraft opens at Carpentry 10, with a first bow, its string and arrows. Nine
  bows and seven arrows, on one ladder to 90.
- Archery has targets, which use no arrows up, and hunts, which use one each and
  bring meat, feathers, pelts and antlers.
- With a bow and arrows owned, a fight opens with shots: a foe takes four seconds to
  come near, and until then only the bow works: two shots, or three with a quick bow.
  A good bow of the player's level is worth **10 to 30% more kills an hour**, arrows
  made and all. Three arrows in four are found again.
  Sword and shield stay in hand. A switch on the Archery page turns it off. Out of
  arrows, the fight goes on as it would without a bow. A great beast that is hurt is
  met with arrows only after a rest, so fleeing and coming back wears none down.
- A bow wears and is upgraded as tools are; a bowstring brings it back.

## 7. Pace

Woodcutting and Forestry reach 50 in about 13 to 16 hours of work and 70 in 34 to
40. The crafts take longer, as everything they use is counted
(`cargo run --release -p tarrowby-idle --example balance`). A later wood teaches a
little less for its time than the one before, or a full ladder would go twice as
fast.

## 8. Questions for Nick

1. Does owned furniture help all the time, the best of each kind? Built: yes.
2. Do chests add bank slots? Built: yes, 4 and 8, the best eight.
3. What do boats give? Built: new places. Trading trips could come later.
4. Are arrows used up? Built: yes, but three in four come back.
5. Is hunting deer, hares and birds all right? Built: yes.
6. Should furniture sell for little? Built: yes, see §4.
7. The two made-up woods are called lanternwood and stillwood. Keep the names?

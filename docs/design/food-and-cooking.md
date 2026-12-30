# Food and cooking

Status: food only rewards, **decided** 2026-12-21 (ticket 0212); the numbers and
the rest proposed by the agent, Nick to confirm. Built so far (ticket 0305):
meals, Nourishment, the food values, auto-eat, 703 recipes on five tabs, and
finding them (§5, **decided** 2026-12-22, tickets 0215 and 0413). Not yet:
Talents, ovens.

## Nick's words

> "many player made resources are in excel sheets like a data mined cooking
> recipe one....."

(From the project brief.)

> "right reward for CCFP like Wurm has is a better idea...... stamina, hunger,
> thirst prob not good"

(Nick, 2026-12-21. CCFP: calories, carbs, fats, proteins.)

## Summary

In Melvor, cooking feeds combat hit points. Here **cooking feeds every
skill**:

- **Eating is never needed.** With no food everything works at its normal
  pace: no hunger, no thirst, no penalty.
- A meal makes you **Well fed** for a while: a small skill gain bonus by its
  **Nourishment**, and four **food values** that each help one thing.
- The **Larder** eats for you, so a stocked one keeps the bonus going while
  you are away.
- Each dish gives a timed **Talent**: +10% gain to one skill, a different skill
  for each player and each recipe, found by eating it.
- Recipes are **containers × heat × ingredient groups**. About ten dishes are
  known; the rest are **found** by trying ingredients, with free hints.

## 1. Well fed, and the Larder

- A meal lasts **45 minutes of work** (30 to 60 by its size) [tune]. It runs
  down only while you work or fight.
- **Served at home** it lasts longer (ticket 0693): a **glazed plate** at home adds
  2% to every dish for each whole ten of its quality, a **porcelain teapot** 3% to
  every drink. Food that is neither, and tonics, stay as they are. A meal keeps
  the time it began with, whatever is put out or taken away while it lasts.
- When it ends, the bonus ends: back to normal, nothing below it.
- **Auto-eat** starts the next meal when one ends: a switch on each food in the
  pantry (`economy.md` §3; it takes the place of the Larder tab proposed first). Of the foods
  switched on, the most nourishing goes first. Later you choose the order:
  - best Nourishment first (default),
  - a dish whose Talent matches the skill you're training,
  - cheapest first.
- With nothing left to eat, the Log says the meal is over. It never stops
  work.
- Eating by hand replaces the meal you are on, after asking if it has more
  than a few minutes left.

## 2. Nourishment

Our name for Wurm's nutrition: how good the meal you are on is, 0 to 100%.

| Nourishment | Skill gain (every skill) |
|---|---|
| no meal | ×1.00 |
| 50% | ×1.05 |
| 100% | ×1.10 [tune] |

```
meal Nourishment = 20% + QL × 0.5% + complexity × 3%     (at most 100%)
```

So raw berries give about 25%, a QL 60 six-ingredient stew about 68%, a QL 95
feast near 100%. [tune]

## 3. The four food values

> "is copying names here a sin? they are real macros" · "Switch to those"

(Nick, 2026-12-21, on Carbs, Protein, Fat and Vitamins. **Decided.**)

The names are plain nutrition words, so nobody needs them explained. Vitamins
take the place of Wurm's calories, which are only the sum of the other three,
and give vegetables, fruit and herbs a use of their own.

Each is 0 to 100% from the dish's ingredients, and lasts as long as the meal.

| Food value | Comes from | Bonus at 100%, less in proportion [tune] |
|---|---|---|
| **Carbs** | bread, grain, potatoes | every action 10% faster |
| **Protein** | meat, fish, eggs | +10% damage; wounds heal 25% faster |
| **Fat** | nuts, olives, rich fish; later butter and cheese | Rested drains 20% slower (built, ticket 0306); favor regeneration +20% (with the Shrine) |
| **Vitamins** | vegetables, fruit, herbs | +5% success chance |

A varied meal carries all four: a stew of meat, potatoes and carrots has
three, and butter makes the fourth. That makes the big mixed dishes worth
cooking, and a plain one still worth eating: bread to work faster, meat for a
fighter.

The extra chance from Vitamins never lowers skill gain: most skill is gained
near even odds, so gain is counted at the chance without the meal (ticket 0305).

The header shows a meal as one small icon with the time left, only while one
lasts. There is no bar to keep full.

## 4. Talents

Our name for Wurm's affinities.

### Meal Talents (timed)

- Every cooked dish gives a **Talent: +10% gain to one skill** for a while.
- **Which skill** is fixed per player and per recipe (from the save's seed),
  so two players' "trout stew" train different skills. Until you eat a dish,
  its Talent shows **"???"**; after, the cookbook remembers.
- Duration: **5 minutes × complexity × QL ÷ 50, at least 5 minutes** (a QL 50, complexity 4
  stew gives 20 minutes) [tune]. Rare dishes last 10% longer, supreme 40%,
  fantastic 90% (Wurmpedia).
- Talents on different skills run side by side. More of the same Talent adds
  time (up to 4 hours a skill), not strength.
- Finding a dish that trains your main skill, then cooking it at high QL,
  is a long-tail goal that ties Cooking to every other skill.

### Permanent Talents

- Every new game starts with **one permanent Talent** (+10%) in a random
  skill (Wurm gives each character one).
- A success in a **lucky moment** (`quality.md` §7) may also grant a permanent
  Talent in that skill; the odds are to set with the ticket that builds it. Up to
  **5 per skill** (+50%).

## 5. Recipes and the Kitchen

### How a recipe is built

| Part | Examples |
|---|---|
| Container | frying pan, cooking pot, saucepan, baking stone, pie dish, cake tin, roasting dish, jar, barrel, still |
| Heat | none, campfire, oven |
| Required ingredients | specific items or **groups**: any meat, any fish, any vegetable, any berry, any mushroom, any herb, any spice, any flour, any dairy, water, salt, oil |
| Optional ingredients | each adds about +5 difficulty and raises complexity and the food values (Wurmpedia) |

The dish's QL comes from Cooking, the ingredients' QL and
the container's QL. Complexity counts the ingredients and the steps behind
them (flour that was milled, meat that was minced). Soups and stews are better with a clay
bowl, preserves with a clay jar and drinks with a clay jug ([`quality.md`](quality.md) §4).

### Known and found

**Decided** 2026-12-22 (open question Q7, option A). Asked "Should I build the
separate pantry and recipe finding the way I've described?", described as "I'd
start players with about 10 dishes and let them find the rest by trying
ingredients, with free hints", Nick said:

> "Ok sure"

The numbers and the details below are the agent's.

- **Known from the start:** ten dishes (Fried meat, Berry mash, Fried fish,
  Fried mushrooms, Baked potato, Vegetable soup, Meat stew, Barley flatbread,
  Oatcakes, Onion bread), the whole Mill, and the 52 goods other dishes are
  made from (butter, dough, stock, rye bread), since those are steps and not finds. The
  other 623 are to find. What the trader sells leads to a dish of the first
  levels, so buying something is never a dead end.
- **Finding one:** on Cooking's Discover tab, pick what to cook in (a cooking
  pot, a frying pan, the campfire alone, no fire) and put in up to six
  ingredients. How many of each isn't asked. A line says at once, for nothing,
  what they come to:
  - a new dish: Cook makes one, and it is learned when done, **burned or not**;
  - a new dish that needs a higher level: it can be saved for later, free;
  - a dish already known, by its name;
  - part of a new dish: what to add ("Try adding any herb");
  - nothing here, but something in another pot; or nothing at all.
- **Hints** lead to one dish and stay with it as they are followed. They go
  first to dishes whose level is met and whose ingredients are at hand, then to
  those whose ingredients can be had now, and among those each player has an
  order of their own (Wurm's "lore"). Followed on, they lead from any
  ingredient to every dish it goes in.
- What is chosen is what goes in: the trout, not the better salmon. A dish
  cooked to learn it is used up, or burned, as any other.
- A dish cooked before there was anything to find stays known.
- A learned recipe is a normal one on its tab.
- Later: **recipe scraps** from some creatures, contracts and the travelling
  merchant.

### How many

703 (tickets 0305, 0307, 0308 and 0218), and two more of the farm's goods. By tab: Hot
food 361, Baking 189, Beverages 88, Dairy 44, the Mill 23.

The datamined Wurm cooking sheet can guide the **structure** (which
containers, which groups, how complexity works). Every recipe name, number
and combination is our own; the sheet's data goes to the private repository
only.

### Slice recipes (the names proposed first)

| Dish | Container, heat | Ingredients |
|---|---|---|
| Fried meat | frying pan, campfire | any meat |
| Fried fish | frying pan, campfire | any fish (when fishing arrives) |
| Roast mushrooms | frying pan, campfire | any mushroom |
| Berry mash | pot, none | any berry ×2 |
| Forager's broth | pot, campfire | water, any vegetable or mushroom ×2 |
| Meat stew | pot, campfire | water, any meat, any vegetable |
| Hunter's stew | pot, campfire | water, any meat ×2, any herb, (any vegetable) |
| Woodsman's hash | frying pan, campfire | any meat, any mushroom, (any herb) |
| Bramble tart filling | pot, campfire | any berry ×3, (honey) |
| Boar roast | roasting dish, campfire | boar meat, (any herb), (salt) |
| Wolf-hide broth | pot, campfire | bone, water, (any herb) |
| Campfire skewer | none, campfire | any meat, any vegetable |

## 6. The cooking skill

One, **Cooking** (Nick, 2026-12-25, ticket 0705: Baking is part of it, and keeps its own
tab). It was two for a day (ticket 0676), and five before that. Its page has a
tab for each kind of work:

| Tab | What it is |
|---|---|
| **Hot food** | 361 recipes |
| **Baking** | bread, pies and cakes: 189 recipes. Goes better in an oven ([`stations.md`](stations.md)), at the campfire without one |
| **Beverages** | 88 recipes |
| **Dairy** | butter and cheese: 44 recipes |
| **Mill** | flour and salt: 23 recipes |

- **Cooking is one ladder.** Its five tabs have something new at almost every level
  from 1 to 95, fourteen recipes at most at one. What goes in a dish opens no later than
  the dish does (a test holds it). The recipes kept their levels, so nobody lost one.
- **The mill, the drinks and the bakes teach less** a piece than a dish does (half, and
  seven tenths of it), so that flour or bread isn't the quick way to every dish.
- **The oven takes the Baking tab's work alone.** Hot food, drinks and dairy stay at the
  campfire.
- An old save's Cooking is the best of Cooking, Baking, Hot food, Beverages, Dairy and Milling. Their
  pets stay (`pets.md` §3).
- Of the drinks, later: **alcohol** carries Carbs; **tea and coffee** slow Rested
  drain 10% for 30 min [tune]; wine and spirits in a sealed barrel **gain QL
  slowly** over game days (Wurmpedia).
- Butchering has a page of its own: corpses into meat, hide, fat and bone
  (`combat.md` §11).

## 7. Spoiling

**Default: nothing spoils in the pantry or the bank.** Pillar 3 (no losses for being away)
wins over Wurm's decay. Corpses don't rot either; the queue just has a size
limit. (An open question offers Wurm-style decay as an option.)

## Where this came from

Wurmpedia *Cooking* (cookbook, known and discovered recipes, lore hints,
optional ingredients +5 difficulty, calories/carbs/fats/proteins and their
effects, temporary affinities per player and per meal, rarity +10/+40/+90%,
wine aging), *Affinity* (one starting affinity, the 15 s windows and their
odds, +10% each up to 5), *Skills* (nutrition bonus). Names and numbers not
from those pages are ours.

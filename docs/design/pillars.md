# Pillars

Status: Proposed by the agent, 2026-12-19; Nick to confirm

## Nick's words

> "p much I want all of the skils etc except in an incremental / idle game"
>
> "take heavy melvor idle ui inspiration without outright copying"

(From the project brief. Nothing in this file is decided yet.)

## The game in one line

An idle crafting-and-survival game where **every Wurm Online skill exists and
rises as a decimal from 0 to 100**, where **every item has a quality**, and
where you build a homestead whose tools, food and gear get better because
*you* made them better, at the pace of a Melvor Idle game you check twice a
day.

## The four pillars

Every design choice is checked against these. When two pillars pull apart,
the lower number wins.

### 1. Quality matters

In Melvor an iron bar is an iron bar. Here every log, lump, plank, meal and
sword has a **quality level (QL) from 0 to 100**, and quality flows down the
chains: better logs make better planks, better planks make better handles,
a better hammer makes better blades, a better pickaxe mines faster and finds
richer ore.

What it means in practice:

- Every action card shows the **QL range it will produce**, next to the time
  and the success chance.
- **Improving** an item (raising its QL step by step with the right tools
  and materials) is its own activity, not a menu click.
- Prices, food value, weapon damage, tool speed and station effects all
  scale with QL.
- The "loot" of the game is mostly *better versions of things you already
  have*, not a longer list of things.

Test: if a new system ignores QL, ask why.

### 2. Every skill counts

There are 63 skills (tickets 0222, 0231, 0350, 0355, 0390 to 0393, 0673, 0675, 0676, 0696, 0705, 0714 and 0716). All of them exist in every build and all of
them can rise. None is a dead entry in a list.

- **Parents and children**: training Blacksmithing also raises Smithing, and
  Smithing helps every smithing child.
- **Tool skills** (Hammer, Saw, Pickaxe...) rise on their own whenever the
  tool is used, and make that tool's actions better.
- **Characteristics** (Might, Reason and the rest) creep up from every skill
  and quietly help everything.
- **Chains**: almost every skill feeds another. Woodcutting feeds Carpentry
  and Firemaking; Firemaking keeps the forge hot for Smithing; Smithing makes
  the tools every gatherer uses; Cooking feeds every skill through
  Nourishment and Talents; Butchering turns combat into leather, fat and
  meat.

Test: for any skill, Nick should be able to ask "why would I train this?"
and the skill page answers it.

### 3. Idle-first and respectful of time

The game runs while you're away and never punishes you for leaving.

- Time away is simulated **exactly as if you had watched it**, up to a cap
  (proposed 12 hours). Past the cap it turns into **Rested** (+50% skill
  gain later), so long absences still pay.
- Nothing decays, dies, or is lost because you didn't log in. Crops wait,
  animals wait, the forge waits, food keeps (see `food-and-cooking.md` §7).
- No daily-login rewards, no streaks, no timers that only tick while the game
  is open, no paid speed-ups.
- Long waits are **"come back later" goals** (meditation levels, crop
  growth, prayers per day) that sit *beside* the main action, never in
  front of it.
- Work orders (a short queue; planned, not built) mean the game doesn't stop just because the
  ore ran out.

Test: a player who opens the game twice a day for five minutes should make
steady, visible progress and never feel cheated.

### 4. Every number explains itself

Melvor players love the bars and hate the "modifier wall". We keep the bars
and fix the wall.

- Every number on screen has a **"why is it this?"** breakdown: hover or
  press a key and see each bonus and where it came from.
- Skill levels show their decimals (Wurm style) so progress is always
  visible, even at 90+.
- Each action shows its **success chance, gain rating, items per hour and
  skill per hour**, computed by the same rules that run the game, so the
  card never lies.
- The in-game Almanac answers "where does this come from / what uses it"
  for every item, generated from the game data.

Test: a player should never need a wiki to make a good choice.

## What the game is not

- Not an MMO: no other players, no trading, no PvP, no kingdoms or wars.
- Not a 3D world: no walking, no terraforming, no tile-by-tile digging.
  Places are lists of nodes and areas.
- Not a Melvor clone: no 1-99 XP levels, no Mastery Pool, no Slayer, no
  Township, no copied screens, icons or names (see `naming.md` and `ui.md`).
- Not a Wurm clone: no Wurm names, gods, places, monsters or art. The
  systems' *shapes* come from Wurm; every name, number and picture is ours.

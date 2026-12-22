# Actions and time

Status: Proposed by the agent, 2026-12-19; Nick to confirm

## Nick's words

(None yet. This file is an agent proposal. The offline cap and Rested are
design question D01.)

## Summary

- You run **one main action at a time** (fell a tree, smith a blade, fight a
  wolf), and it repeats until you stop it, it runs out of inputs, or its
  target is met. **Passive things** (crops growing, animals, charcoal piles,
  fires burning, meditation cooldowns) run beside it.
- Each attempt has a **timer**, a **success chance** and a **gain**. All three
  are on the action card before you start.
- A short **work-order queue** starts the next job when one ends.
- **Stamina** and **hunger** shape a working rhythm but never stop the game.
- Time away is simulated **exactly** up to **12 hours**; beyond that it
  becomes **Rested** (double skill gain later) if you own a bed.

## 1. The timer

```
time = base time of the action
     × skill speed      (×1.0 at skill 0, ×0.7 at 100) [tune]
     × tool speed       (×1.0 at QL 0, ×0.7 at QL 100, after damage) [tune]
     × Quickness        (−0.2% per point above 10.5)
     × station          (a good forge or oven: up to −20%)
     × Familiarity      (up to −10%)
     × enchants, rarity
never below the action's minimum time
```

Typical numbers [tune]:

| Action | Base | Minimum |
|---|---|---|
| Fell a birch | 6 s | 2.5 s |
| Mine iron ore | 7 s | 3 s |
| Saw planks from a log | 4 s | 1.5 s |
| Smelt a lump | 8 s | 3 s |
| Smith a hatchet head | 12 s | 4 s |
| An improve step | 5 s | 2 s |
| Cook a stew | 10 s | 4 s |
| A combat swing | 2-3 s | weapon's own |
| Meditate | 2 min | 2 min |

A beginner with a QL 10 tool fells a birch in about 6 s; a skill-90 woodcutter
with a QL 90 enchanted axe in about 3 s. Gain is linear in time, so a faster
action gives the **same skill per hour** and **more items per hour**.

## 2. Success chance

The action compares your **effective skill** (`skills.md` §3) with the
action's **difficulty** (which can depend on the material: oak is harder than
birch, and on the item's QL when improving). The difference sets the chance:

| Effective skill − difficulty | −40 | −20 | −10 | 0 | +10 | +20 | +40 |
|---|---|---|---|---|---|---|---|
| Success chance | 2% | 15% | 30% | 50% | 70% | 85% | 98% |

Smooth in between, never below 1% or above 99% (a few actions, like
assembling a head onto a shaft, never fail). [tune]

**On failure** [tune]:

- Gathering: nothing gathered; the tool still wears.
- Making: **half** of each input is used up (rounded down), nothing made.
- Improving: a little damage; 1 in 10 failures also loses some QL.
- Combat: a miss.

The card shows the live chance, so "is this worth it?" is always answerable.

## 3. Familiarity

Every action has its own Familiarity, 0-100, earned by completions. It makes
that action a little faster, a little surer, its QL a little steadier, and at
50 and 100 sometimes saves an input. Full table in `skills.md` §8. It is
never spent.

## 4. Work orders (the queue)

Melvor's biggest missing feature, and Wurm's own action queue (its length
grows with Mind Logic; ours with Reason).

- **3 order slots** at the start, **+1 at Reason 25, 30, 40 and 50** (7
  max).
- An order is an action plus an end: **a count** ("make 20 planks"), **a
  QL** ("improve until QL 40"), or **until inputs run out**.
- When an order ends or can't continue (out of logs, tool broke, bank full),
  the next order starts. If none is left, the character idles and the header
  says why.
- **Chains** are just orders in a row: "mine 50 iron, smelt it all, smith
  nails until out of lumps".
- A **loop** toggle repeats the whole list.
- Orders run the same while you're away.

## 5. Stamina

| What | Proposed [tune] |
|---|---|
| Pool | 100 (+1% per Endurance point above 10.5) |
| Cost per attempt | light work 0.2 (jewelry, cooking), normal 0.4, heavy 0.6 (felling, mining, digging) |
| Regeneration while working | 2 per minute (+0.5% per Endurance point above 10.5) |
| **Rest at** (a setting) | 30 by default, adjustable 0-50 |
| Resting | "Catching breath...": 25 per minute until full, then the action resumes on its own |
| Below 30 stamina | gain ×0.5 (Wurmpedia) |
| Rested | stamina regeneration ×3 (Wurmpedia's sleep bonus) |

With the defaults, heavy work runs about 17 minutes and rests about 3, so
**about 85% of the time is working**; light work is about 95%. Endurance,
good food (Vigour, see `food-and-cooking.md`) and Rested push it up. The
"rest at" setting is a small choice: rest at 0 to work longer (at half gain
below 30), or at 30 to never dip into the penalty.

## 6. Hunger

Fullness from 0 to 100%, falling **1% per minute of work** [tune]. The
**Larder** eats your best allowed food when fullness drops below **40%**. A
meal fills 20-60% depending on its size, so you eat roughly every **45
minutes** of work (~16 meals over 12 hours away). Hunger never stops the
game: at 0% you are *Hungry* (stamina regeneration halved, Nourishment fades).
Details in `food-and-cooking.md`.

## 7. Time away

### What happens

- The game remembers when you left. When you come back, it **simulates every
  attempt, swing and tick** you missed, exactly as if the game had been open.
  Same rolls, same results: **away play equals live play**.
- The simulated time is capped at **12 hours** (D01) [tune; shop and
  meditation upgrades may raise it].
- Catching up is fast: 12 hours of the fastest action is about 20,000
  attempts and takes a few seconds behind a progress bar.
- Short gaps (a hidden browser tab, a sleeping laptop, an alt-tab) are
  credited the same way, quietly.
- Daily limits (prayers, meditation sessions) and growth timers (crops,
  pregnancies, cooldowns) count **simulated time**, so changing the system
  clock gains nothing.

### Beyond the cap: Rested

Our version of Wurm's sleep bonus.

| What | Proposed (D01) [tune] |
|---|---|
| Earned | **1 minute of Rested per 10 minutes away beyond the cap**, only if you own a **bed** (a homestead project) |
| Bed quality | a straw bed earns 75%; a better bed's QL adds up to +25% |
| Cap | **5 hours** of Rested (Wurmpedia's cap) |
| Effect | **×2 skill and characteristic gain**, **×3 stamina regeneration** while it lasts (Wurmpedia) |
| Not affected | faith, favor, items, coins |
| Drain | one second per second of working time |
| Freeze | a toggle keeps it for later (Wurm's `/fsleep`), e.g. for a hard improve session near 90 |

Example: away 24 hours with a bed → 12 hours simulated, then 12 extra hours →
72 minutes of Rested.

Wurm earns 1 minute per 24 minutes of sleep; we are more generous because
the offline cap already does most of the work.

### The away summary

Our own card, titled **"While you were away"** (never Melvor's wording). It
shows after a gap of **5 minutes or more**; shorter gaps get a toast.

It lists:

- time away and time simulated (and how much became Rested);
- what was running, and **when and why it stopped**, if it did ("ran out of
  iron ore after 3 h 10 min");
- each skill's before → after, with whole numbers crossed highlighted;
- items gained and used, with average QL;
- food eaten, kills, deaths, Sparks and rares, coins;
- work orders completed.

Everything is also written to the **Log** page.

## 8. Passive tracks

These run alongside the main action, live and away:

| Track | Clock |
|---|---|
| Farm plots | growth stages over hours; tending raises QL and yield; a ripe crop waits for you (Wurm's rot is off by default, see `open-questions.md`) |
| Ranch | animal care needs, pregnancies, eggs and milk |
| Fires and stations | fuel burns over time; a lit forge stays hot |
| Charcoal piles | burn for hours, then yield charcoal |
| Prayers | a daily allowance in simulated days |
| Meditation | sessions and path levels on real-time cooldowns |
| Rarity | the Spark clock (active working time only) |

## Where this came from

Wurmpedia *Sleep bonus* (5 h cap, ×2 gain, ×3 stamina regeneration, no effect
on faith and favor, freeze), *Skills* (gain linear in time, low-stamina
penalty), *Characteristics* (Mind Logic and the action queue). Melvor's
offline cap and "Welcome back" summary as the genre convention we answer.

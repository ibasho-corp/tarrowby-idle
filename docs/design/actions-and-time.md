# Actions and time

Status: Proposed by the agent, 2026-12-19; Nick to confirm

## Nick's words

(This file is an agent proposal but for *What goes on when work ends* in §1, which he
decided on 2026-12-27. The offline cap and Rested are design question D01.)

## Summary

- You run **one main action at a time** (fell a tree, smith a blade, fight a
  wolf), and it repeats until you stop it, it runs out of inputs, or its
  target is met. **Passive things** (crops growing, animals, charcoal piles,
  fires burning, meditation cooldowns) run beside it.
- Each attempt has a **timer**, a **success chance** and a **gain**. All three
  are on the action card before you start.
- A short **work-order queue** starts the next job when one ends.
- **Nothing wears the character down**: no stamina, no hunger, no thirst, no
  forced breaks. Good food only adds (`food-and-cooking.md`).
- Time away is simulated **exactly** up to **12 hours**; beyond that it
  becomes **Rested** (half as much skill gain again, later) if you own a bed.

## 1. The timer

```
time = base time of the action
     × skill speed      (×1.0 at skill 0, ×0.75 at 50, ×0.5 at 100) [tune]
     × tool speed       (×1.1 at QL 0, ×1.0 at 50, ×0.8 at 100) [tune]
     × Quickness        (−0.2% per point above 10)
     × station          (a good forge or oven: up to −20%)
     × Familiarity      (up to −10%)
     × enchants, rarity
never below the action's minimum time
```

Typical numbers [tune]:

| Action | Base | Minimum |
|---|---|---|
| Fell a birch | 5 s | 2.5 s |
| Mine iron ore | 7 s | 2.5 s |
| Saw planks from a log | 4 s | 1.5 s |
| Smelt a lump | 8 s | 3 s |
| Smith a hatchet head | 12 s | 4 s |
| An upgrade step | 16 s | 6 s |
| Cook a stew | 10 s | 4 s |
| A combat swing | 2-3 s | weapon's own |
| Meditate | 2 min | 2 min |

A beginner with a QL 10 tool fells a birch in about 5 s; a woodcutter at skill
90 with a QL 90 axe reaches the 2.5 s minimum. Gain is linear in time, so a faster
action gives the **same skill per hour** and **more items per hour**.

### What goes on when work ends (ticket 0741)

**A standing rule, for all there is and all that comes:** whatever ends by itself (its
material, fuel, bait or tool is gone, so many are made, a road or a building is finished, a round
finds nothing due, a fight is given up) goes back to **the last gathering** the character
was at, live and away alike. Gathering here is work that brings things in, takes nothing for
it and has no end of its own: felling, mining, digging, foraging, herbs, prospecting, fishing. It never goes back to work that uses things up: that is the player's
to begin.

- It goes on with no end, also where so many had been asked for.
- Make 1, a building and a round go back to what they took the place of, whatever it was; when
  that ends in turn, the gathering follows.
- **Stop** and leaving a fight stop: nothing comes back. The next work the player begins still
  goes back to the last gathering when it ends.
- A fight goes back only when it is given up for good: no weapon, or beaten with no easier foe
  left. After a death it does so once the character is back. A rest between foes is no end.
- With the gathering unable to go on (no room, its tool gone), the character stops.
- **Bait only helps.** Five waters (Chalk stream, Deep lake, Cod bank, Lobster ground, Moonlit
  deep) take one bait a cast. Without any they are fished just the same, but a cast takes twice as
  long: half the fish an hour, the same chance and quality, and the same skill an hour, as with any
  slower action. Work begun with bait in the bank uses it; when it runs out the character fishes on at
  the same spot without, and leaves new bait alone until the player starts it again. Going back to
  such a water by itself uses none. Make 1, a building or a round goes back to the player's own work
  as it was, with its bait. The same holds for any gathering to come that something only speeds up
  (`without` in its row).
- Loads in stations burn beside the work and end nothing.

## 2. Success chance

The action compares your **effective skill** (`skills.md` §3) with the
action's **difficulty** (which can depend on the material: oak is harder than
birch, and on the item's QL when upgrading). The difference sets the chance:

| Effective skill − difficulty | −40 | −20 | −10 | 0 | +10 | +20 | +40 |
|---|---|---|---|---|---|---|---|
| Success chance | 2% | 15% | 30% | 50% | 70% | 85% | 98% |

Smooth in between, never below 1% or above 99% (a few actions, like
assembling a head onto a shaft, never fail). [tune]

**On failure** [tune]:

- Gathering: nothing gathered; the tool still wears.
- Making: **half** of each input is used up (rounded down), nothing made.
- Upgrading: the material is used and the pass is worth less; the item
  never loses QL.
- Combat: a miss.

The card shows the live chance, so "is this worth it?" is always answerable.

## 3. Familiarity

Every action has its own Familiarity, 0-100, earned by completions. It makes
that action a little faster, a little surer, its QL a little steadier.
Full table in `skills.md` §8. It is
never spent.

## 4. Work orders (the queue)

*Planned: not built yet.*

Melvor's biggest missing feature, and Wurm's own action queue (its length
grows with Mind Logic; ours with Reason).

- **3 order slots** at the start, **+1 at Reason 15, 20, 30 and 40** (7
  max).
- An order is an action plus an end: **a count** ("make 20 planks"), **a
  QL** ("upgrade until QL 40"), or **until inputs run out**.
- When an order ends or can't continue (out of logs, no tool, bank full),
  the next order starts. If none is left, the character idles and the header
  says why.
- **Chains** are just orders in a row: "mine 50 iron, smelt it all, smith
  nails until out of lumps".
- A **loop** toggle repeats the whole list.
- Orders run the same while you're away.

## 5. No stamina, no hunger

> "right reward for CCFP like Wurm has is a better idea...... stamina, hunger,
> thirst prob not good"

(Nick, 2026-12-21, after playing the first build. **Decided**, ticket 0212.)

Work never pauses by itself for a tired or hungry character. The first build
had a stamina bar: about 14 minutes of felling, then a 2 minute break. It cost
an eighth of the time and gave the player nothing to choose. What a character
eats is a bonus to earn, never an upkeep to pay: `food-and-cooking.md`.

## 6. (Hunger: removed, see 5)

## 7. Time away

### What happens

- The game remembers when you left. When you come back, it **simulates every
  attempt, swing and tick** you missed, exactly as if the game had been open.
  Same rolls, same results: **away play equals live play**.
- The simulated time is capped at **12 hours** (D01), and each whole point of
  Endurance above 10 adds **15 minutes**: about 15 h 30 at 25, 19 h at 40
  [tune; shop and meditation upgrades may raise it too].
- Catching up is fast: 12 hours of the fastest action is about 20,000
  attempts and takes a few seconds behind a progress bar.
- Short gaps (a hidden browser tab, a sleeping laptop, an alt-tab) are
  credited the same way, quietly.
- Daily limits (prayers, meditation sessions) and growth timers (crops,
  pregnancies, cooldowns) count **simulated time**, so changing the system
  clock gains nothing.

### Beyond the cap: Rested

> "yes"

(Nick, 2026-12-22, to: "+50% skill gain for up to 8 hours, instead of double
for up to 5.")

The idea came from Wurm's sleep bonus; the numbers are ours since ticket 0224.

| What | Effect and cap decided (above); the rest [tune] |
|---|---|
| Earned | **1 minute of Rested per 6 minutes away beyond the cap** with the best bed, only if you own a **bed** (made at the carpenter's bench until the homestead's projects come) |
| Bed quality | the worst bed earns 50% of that; its QL makes up the rest |
| Cap | **8 hours** of Rested |
| Effect | **+50% skill and characteristic gain** (×1.5) while it lasts |
| Not affected | faith, favor, items, coins |
| Drain | one second per second of working time, a fifth slower on a meal full of Fat (`food-and-cooking.md` §3) |
| Freeze | a click on it in the header keeps it for later, e.g. for a hard improve session near 90 |

Built in ticket 0306. It is credited when the time away has been played, so the
run itself never spends it.

Example: away 24 hours with a bed of quality 50 → 12 hours simulated, then 12
extra hours → 90 minutes of Rested. Eight full hours are worth four extra hours
of gain; five at double were worth five.

### The away summary

Our own card, titled **"While you were away"** (never Melvor's wording). It
shows after a gap of **5 minutes or more**; shorter gaps get toasts:
the time away, the levels reached and why the work stopped.

It lists:

- time away and time simulated (and how much became Rested);
- what was running, and **when and why it stopped**, if it did ("ran out of
  iron ore after 3 h 10 min"); then the gathering it went back to, and for how long;
- each skill's before → after, with whole numbers crossed highlighted;
- items gained and used, with average QL;
- what was found rare, first, and when; food eaten, kills, deaths, coins;
- work orders completed;
- what the levels reached opened, by name.

What came in is listed first, the most of it on top, and what was used up is a
minus in a quiet ink. When the work stopped for want of something, its first
button goes to where more is had. A gap of days says how much of it counted, and
what a bed would make of the rest. A second gap before the card is read is added
to it, so nothing is lost unread, and in its first half second only its own
buttons close it.

Everything is also written to the **Log** page, whose **Last time away** opens the
card again. The game opens on the page of the work that was running.

## 8. Passive tracks

These run alongside the main action, live and away:

| Track | Clock |
|---|---|
| Farm plots | a crop ripens by the time alone, live or away, and waits; so does the tending it could have had ([`farming.md`](farming.md)) |
| Ranch | animal care needs, pregnancies, eggs and milk |
| Fires | burn only while you work at them ([`stations.md`](stations.md) §3) |
| Kilns and charcoal piles | go on for 1 to 10 hours, then load themselves again ([`stations.md`](stations.md) §4) |
| Prayers | a daily allowance in simulated days |
| Meditation | sessions and path levels on real-time cooldowns |
| Rarity | the wait for a lucky moment (work and fights only) |

## Where this came from

Wurmpedia *Sleep bonus* (5 h cap, ×2 gain, no effect
on faith and favor, freeze), *Skills* (gain linear in time, low-stamina
penalty), *Characteristics* (Mind Logic and the action queue). Melvor's
offline cap and "Welcome back" summary as the genre convention we answer.

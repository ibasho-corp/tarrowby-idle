# Spirit: faith, enchanting and meditation

Status: Proposed by the agent, 2026-12-19; Nick to confirm

## Nick's words

> "I kinda like paving, exorcism, and preacching, well, what can we turn these
> 3 into instead"

(Nick, 2026-12-22, ticket 0222. Exorcism became Ghost Hunting and preaching
became Storytelling, two skills of their own tied to no deity: `skills.md`
§5.2. The rest of this file is an agent proposal. Whether priests may improve
items is design question D03.)

## Summary

Two long, "come back later" tracks that run beside the main grind:

- **Faith** (Shrine page): follow one of **four deities of our own**, pray
  daily to build **faith**, and at faith 30 choose to be **ordained**. A
  priest casts **enchants** with **favor** (lasting upgrades on tools,
  weapons, armour and food) but, as in Wurm, **can no longer improve items**.
- **Meditation**: a skill that rises a few times a day, plus one of **five
  paths of our own** whose levels unlock over weeks of real time and give
  titles, passive bonuses and a few abilities.

No Wurm god, spell, path or title appears; see `naming.md`.

## 1. The four deities

Wurm has three light gods and one dark. We vary that: **two light, one
neutral, one dark**. All names are proposals.

| Deity | Nature | Domain (flavour and skills) | Follower perk (no priesthood needed) [tune] |
|---|---|---|---|
| **Tavra, the Hearth-Keeper** | light | fire, forge, home: Smithing family, Firemaking, Pottery, Cooking | lit stations burn fuel 20% slower |
| **Sevrine, the Lantern Below** | light | memory, water, lore: Fishing, Mapmaking, Archaeology, Restoration, Remedies | meal Talents last 15% longer |
| **Oskeld, the Green Warden** | neutral | growth, beasts, weather: Farming, Forestry, Foraging, Fishing, Ranching | crops grow and animals mature 10% faster |
| **Vosk, the Gnawing Dark** | dark | hunger, night, ruin: Butchering, Thievery, combat | each butchered corpse gives one extra unit; meals last 10% longer |

**Alignment** (−100 to +100, starting at 0) is a light number: killing
hostile creatures and praying to a light deity raise it a little; praying to
Vosk, stealing and some dark acts lower it. Light deities need alignment 0 or
more to ordain; Vosk needs 0 or less. The strongest enchants need 50 or more
in the deity's direction.

Changing deity as a follower costs all your faith. A priest must renounce
first.

## 2. Faith

**Devotion is a level, raised at the shrine** (decided 2026-12-28, ticket 0748), and no skill: it is
not in the list of skills, no work trains it by the way, and it comes with the shrine. How prayer
raises it, and what it has to do with the faith below, is worked out with the shrine.

| What | Proposed [tune] |
|---|---|
| Range | 0-100 (4 decimals, shown with 2) |
| Prayer | a 30 s action on the Shrine page; trains Prayer |
| Daily allowance | the first **5 prayers** of each game day give full faith, the next 5 a quarter, then none (the skill still rises) |
| Faith per full prayer | about 1.0 at faith 0, 0.5 at 50, 0.2 at 90; +25% at an altar of your deity |
| Pace target | faith **30 in about a week** of daily prayers, 60 in about six weeks, 90 in about five months |
| Not affected by | Rested (Wurmpedia: sleep bonus does nothing for faith or favor) |

A "game day" is 24 hours of simulated time, so the allowance works the same
while you're away and the system clock can't cheat it.

## 3. Priesthood (D03)

At **faith 30** the Shrine offers **ordination**. It is a real fork, as in
Wurm:

| Ordained | Effect |
|---|---|
| Gains | the **Channeling** tab: enchants; the deity's **Rite** (below) |
| Loses | **the Upgrade tab** (Wurm: priests can't improve) |
| Drops below 30 faith | priesthood is lost and faith falls to 20 (Wurm) |
| Renounce | any time: back to follower, faith falls to 20, **7 game days** before ordaining again |

Default (D03): the strict Wurm rule. The open question offers softer
versions (an Acolyte helper who casts for a layperson at lower power, or a
vow you can switch on a cooldown). The point of the rule: Wurm players run a
crafter and a priest as two characters; with one character the player has to
plan *when* to be which.

**Rites** (priest, faith 70+): once every 3 game days, a 2-minute ritual that
gives **1 hour of Rested** (a nod to Wurm's rite spells). [tune]

## 4. Favor

| What | Proposed [tune] |
|---|---|
| Pool | up to your faith (+1% per Attunement point above 10) |
| Regeneration | slows as it fills: 0-30% of the pool in about 1 hour, 30-60% in about 3 hours (Wurmpedia: three times as long), 60-100% in about 6 hours. Empty to full ≈ 10 hours, one casting session per check-in |
| Helped by | Fat (food), Attunement, an altar |

## 5. Enchants

An enchant is an action on one item: it spends favor, rolls **Channeling**
(+ Resolve) against the enchant's difficulty, and on success sets a **power**
from about 1 to 110. Effects grow in a straight line with power. Casting
again **replaces the enchant only if the new power is higher**, so an enchant
is a long-term upgrade target. An item holds **up to 2 enchants** [tune].

Each deity teaches its own list (names ours; functions follow Wurm's spell
families):

| Deity | Enchant | On | Effect at power 100 [tune] | Unlocks at Channeling |
|---|---|---|---|---|
| Tavra | **Quickhand** | tool | −20% action time | 10 |
| Tavra | **Kindled Blade** | weapon | +25% damage as Burn | 30 |
| Tavra | **Larder's Grace** | food (a stack) | +50% Nourishment, +25% Talent time | 20 |
| Tavra | **Hearthward** | armour | +20% reduction vs Burn and Cold | 50 |
| Sevrine | **Lessonmark** | tool | +20% skill gain with it | 10 |
| Sevrine | **Rimebite** | weapon | +25% damage as Cold | 30 |
| Sevrine | **Steady Hand** | crafting tool | +10 effective skill when improving | 50 |
| Oskeld | **Green Tide** | farm plot | +50% yield on its next harvest | 10 |
| Oskeld | **Wild Bounty** | gathering tool | +10% chance of a double yield | 30 |
| Oskeld | **Barkhide** | armour | +20% damage reduction | 40 |
| Oskeld | **Swift Hooves** | animal | −20% travel and trip time | 60 |
| Vosk | **Hollow Bargain** | tool | −12.5% action time **and** +12.5% skill gain | 10 |
| Vosk | **Marrowdrink** | weapon | heals 20% of damage dealt | 30 |
| Vosk | **Gnawing Blight** | weapon | +25% damage over 6 s | 50 |

Favor cost: 10-60 by enchant [tune].

## 6. Cleansing

The Exorcism tab is gone (ticket 0222). It was to take an unwanted enchant off
an item and to cleanse "sunder-touched" loot (gear from the Sunderings with a
small curse). Who does that instead, Ghost Hunting or Channeling, is asked
with ticket 0228; until the Sunderings are built, nothing needs it.

## 7. Meditation

### The skill

- Needs a **meditation rug** (Cloth tailoring, or the travelling merchant).
- A **session** takes 2 minutes. Below Meditation 20 every session can give
  skill. From 20 on, only **5 sessions a game day, 30 minutes apart, then one
  every 3 hours** give skill (Wurm's schedule).
- **Sessions happen on their own** (proposed): if you own a rug and a session
  is due, it runs beside your work and takes no time from it. You can also run
  Meditate as your main action.
- A rug whose QL suits your skill gives the best chance of a gain (Wurm:
  lower QL rugs for higher skill); the card shows the best rug you own.

### The paths

At **Meditation 15** you may choose one of five paths (ours):

| Path | Theme | Passive bonuses lean toward [tune] | Example titles |
|---|---|---|---|
| **The Lantern** | knowledge | Familiarity, skill gain, the Almanac | Seeker, Reader, Scribe ... Keeper of Lamps |
| **The Mountain** | strength | Might, carry, mining and felling | Stone-footed, Hauler, Bulwark ... Mountain-heart |
| **Stillwater** | care | healing, Nourishment, crops and animals | Mender, Tender, Shepherd ... Still Pool |
| **Embers** | fury | combat damage and swing speed | Spark-eyed, Brand, Pyre ... Ember-lord |
| **The Moth** | strangeness | random boons, more lucky moments, odd Talents | Wanderer, Dreamer, Lamp-chaser ... the Unmoored |

**Levels** (12, against Wurm's 15). Each needs a Meditation minimum and a
wait in **simulated real time** since the last level [tune]:

| Level | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Wait | 12 h | 1 d | 2 d | 3 d | 4 d | 5 d | 7 d | 7 d | 10 d | 10 d | 14 d | 14 d |
| Meditation | 15 | 15 | 15 | 20 | 25 | 30 | 40 | 50 | 60 | 70 | 80 | 90 |

About **78 days** from the first level to the last (Wurm's ladder takes about
190 days).

- When a level is due, a meditation session may bring the path's
  **question**: a short reflection with three answers. By default **every
  answer passes** (they only colour your title); see the open question for
  Wurm's "wrong answer resets the wait".
- Every level gives a **title** and a small **passive** (for example +1%
  gain in the path's skills per level). Levels **3, 6, 9 and 12** add an
  **ability** with a cooldown, for example:
  - Lantern 6, *Recall*: reveal the Talent of one uneaten dish (weekly).
  - Mountain 6, *Second Wind*: the next 10 minutes of work go 10% faster (daily) [tune].
  - Stillwater 6, *Tend*: heal 50 wounds, usable in a fight (hourly).
  - Embers 6, *Flare*: +30% damage for 30 s (hourly).
  - Moth 9, *Flutter*: the job under way is a lucky one (weekly).
- **Leaving a path** loses its levels and waits **3 game days** before
  joining another (Wurm: 24 hours). Meditation skill is kept.

## Where this came from

Wurmpedia *Meditating* (rugs, 2-minute sessions, the daily schedule above 20,
joining at 15, path levels on real-time waits, questions, leaving), *Sleep
bonus* (no effect on faith and favor; rites give sleep bonus), *Favor* and
*Priest* (faith 30 to ordain, priests can't improve, falling below 30, favor
regenerating slower as it fills). Deities, enchants, paths, titles and
numbers are ours.

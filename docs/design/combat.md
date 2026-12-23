# Combat

Status: Proposed by the agent, 2026-12-19; Nick to confirm

## Nick's words

> "prob should have a piece of gear to start like a basic 1h sword & shield"

(2026-12-22, on a picture of the Combat page where a new player fights with a
carving knife. Ticket 0219: §9, *What a new player holds*. The numbers are the
agent's.)

The rest of this file is an agent proposal. The cost of death is design
question D04.

## Summary

Idle auto-combat like Melvor (pick an area, pick a creature, the swings
happen on timers), shaped by Wurm:

- **Your weapon's skill** does the hitting, helped by **Fighting** (the
  parent) and a **fight mode** (Aggressive, Normal, Defensive), each its own
  skill.
- **Focus** builds during a fight; **stance** aims at a creature's weak zone.
- You take **wounds**, not hit points. Food doesn't heal; **natural healing
  and First aid** do. You **retreat** on your own before it goes badly.
- Kills leave **corpses**: butcher them for meat, hide, fat and bone, which
  feed Cooking, Leatherworking and the Apothecary. Combat is part of the
  crafting web, not a separate game.
- Death is mild: your gear wears a little, nothing is lost (D04).

## 1. The fight loop

1. Pick an **area**, then a **creature** (or "any in this area").
2. You and the creature each have a **swing timer** (your weapon's speed vs
   the creature's).
3. Each of your swings is a **skill check**: your effective weapon skill vs
   the creature's defense, using the same chance table as all actions
   (`actions-and-time.md` §2).
4. A hit deals damage; the creature's swings do the same to you, against
   your defense.
5. At 0 health the creature dies: loot, a corpse, gain. The next one
   appears after a short pause (3-5 s).
6. If your wounds pass the **retreat line**, you flee and the fight stops
   (going back on your own is planned: §7).

Each swing trains the **weapon's skill** (one for each group: a longsword
trains Swords), the **fight mode's skill**, and **Fighting**. Fighting
grows best against creatures near your own strength; easy kills teach little
(Wurm). Each creature shows a label against you: **Easy / Fair / Hard /
Deadly**. Starting rule (ticket 0507): the word weighs the wounds a kill is
expected to cost you, as you are now, against your retreat line: under a
tenth of it Easy, under 35% Fair, under all of it Hard, else Deadly.

## 2. Your numbers

```
to hit    = effective weapon skill + Fighting ÷ 10 + focus + mode + weapon QL bonus
            versus the creature's defense
damage    = weapon damage range
            × weapon QL (×0.5 at QL 0, ×1.5 at QL 100)
            × Might (+0.5% per point above 10)
            × mode × focus
            × 1.6 on a critical hit
            − the creature's armour against that damage kind
your defense = Finesse + Defensive fighting ÷ 10 + shield skill + mode + armour
```

Critical hits: **7%** base, **+10%** when your stance matches the creature's
weak zone [tune].

## 3. Fight modes

| Mode | Unlocks | Effect [tune] | Trains |
|---|---|---|---|
| Normal | from the start | balanced | Footwork |
| Aggressive | Fighting 5 | +15% damage, +10% to hit, −20% defense | Onslaught |
| Defensive | Fighting 15 | −25% damage, −10% to hit, +30% defense, +10% parry | Guard |

The mode is Melvor's "attack style" choice with Wurm's names and rules. The
slice has Normal only.

## 4. Focus

A bar from 0 to 100% that fills evenly over the **first 60 seconds** of a
fight, whatever your skill. Full, it gives **+15% to hit and +15% damage**,
and in proportion before that [tune]. It starts empty in each fight, so long
fights against big creatures ramp up. (Our own shape since ticket 0223; not
built yet.)

## 5. Stance and weak zones

Three zones: **High** (head), **Mid** (body and arms), **Low** (legs and
feet). You pick a stance before or during a fight. Each creature has a weak
zone (data, shown once you've killed it 10 times): aiming there gives
+10% crit chance. A small knowledge puzzle per creature, then set and forget.

## 6. Special moves

Passive moves at Fighting thresholds (our names) [tune]:

| Fighting | Move | Effect |
|---|---|---|
| 30 | Sweep | in Aggressive mode, every 8th swing strikes twice |
| 50 | Riposte | in Defensive mode, a parry gives a free swing |
| 70 | Hamstring | with a Low stance, a crit slows the creature's swings 20% for 10 s |
| 90 | Skull-ringer | with a High stance, a crushing crit stuns for 2 s |

## 7. Wounds, healing and retreat

| What | Proposed [tune] |
|---|---|
| Health | 100 (+0.3% per Might point above 10) |
| Wounds | taken by damage kind: Crush, Slash, Pierce, Bite, Burn, Cold (some creatures add Venom over time) |
| Natural healing | 4 wounds a minute when not in a fight; a trickle between fights |
| First aid (Homestead phase) | auto-applies a healing cover when wounds pass a line you set; heals 10-30 by cover QL and First aid skill; trains First aid |
| Retreat line | **70%** wounds: you flee |
| Food | does **not** heal at once (Wurm); a meal high in Protein adds damage and heals wounds faster (`food-and-cooking.md`) |

**Built so far:** at 70 wounds you flee and the fight stops. You can start it
again as soon as you are under 70. After a death you are out for a minute, come
back with 50 wounds, and the fight stays stopped. **Not built:** going back by
itself (once healed to 20), the retreat setting, the three-deaths rule.

Going back by itself is what would make idle combat last: a fight you can't win
turns into a slow loop of fight, retreat, heal, not a death spiral.

## 8. Death (D04)

- At 100 wounds you fall. You wake at the homestead **60 seconds** later at
  half health.
- **Every worn item and your weapon wear as by an hour of use** (`quality.md` §6). No items, coins or
  skill are lost.
- *Not built:* with "keep fighting" on, you go back. **Three deaths within an hour stop
  combat** (safety, especially while away), with a note in the Log.

## 9. Gear

| Slot | Covers zone | From |
|---|---|---|
| Head | High | Cloth tailoring, Leatherworking, Armoursmithing |
| Torso, Arms, Hands | Mid | same |
| Legs, Feet | Low | same |
| Main hand | | weapon (any weapon group), or a tool used as a weapon (hatchet, carving knife) |
| Off hand | | shield (one skill, Shields) |
| Neck, 2 rings | | Jewelry making (Breadth phase) |

Armour reduces damage by kind (at QL 50; ×1.5 at QL 100) [tune] [verify
Wurm's armour table]:

| Armour | Crush | Slash | Pierce | Bite | Burn | Cold | Swing speed |
|---|---|---|---|---|---|---|---|
| Cloth | 5% | 10% | 5% | 10% | 5% | 15% | |
| Leather | 15% | 15% | 10% | 20% | 10% | 10% | |
| Studded leather | 20% | 20% | 15% | 25% | 10% | 10% | −2% |
| Chain | 15% | 35% | 25% | 30% | 5% | 5% | −5% |
| Plate | 35% | 40% | 30% | 40% | 10% | 5% | −10% |

### What a new player holds

**Decided** (Nick, 2026-12-22, ticket 0219): a one-handed sword and a wooden
shield, both in hand from the start, QL 10 like the starting tools.

| Thing | Damage | Swing | Damage a second | Skill |
|---|---|---|---|---|
| Carving knife | 1-3 | 2.0 s | 1.0 | Carving knife |
| Hatchet | 2-6 | 3.0 s | 1.3 | Axes |
| **Shortsword** | 2-6 | 2.4 s | 1.7 | Swords |
| Basic sword | 1-5 | 2.4 s | 1.3 | Swords |

(Before quality, which all four share: ×0.6 at QL 10.) [tune]

- What is in hand is used, and isn't sold while it is. With nothing in a hand,
  the best thing owned for it is used, as tools are. The Arms page puts
  another weapon or shield in hand: "Use in fights".
- A player from before there was a sword loses nothing and is given nothing
  unasked: the Trader gives a basic sword and a basic shield (QL 5) for nothing
  to who has none, and each goes in hand if that hand is empty.
- The sword is made in Smithing (Blacksmithing 6: a blade, then a handle), the
  shield in Carpentry (6: planks, nails, a handle).
- A two-handed weapon will take the shield off; there is none yet.
- The picture of the character shows what is in hand, and never what isn't.

Shields: a chance to **block** a blow completely, from the shield's skill and
QL (about 10% at skill 20, 35% at 90 [tune]; built in ticket 0219: 7% for a new
player, the skill helped by the shield's QL as a tool's is). Only a block
trains the shield's skill, and it teaches much, as blocks are few. In the
slice a shield does nothing else: its skill isn't in your defense yet. Shield
bashing adds a small stun chance. Gear wears with use and is upgraded, which ties fighters into Smithing,
Carpentry and Tailoring.

## 10. Areas and creatures

Generic animals keep their names; Wurm-coined monsters and named uniques
are replaced by our own (`naming.md`). All numbers [tune].

| Area | Fighting band | Creatures (health · defense · damage kind) | Unlock |
|---|---|---|---|
| **The treeline** | 1-25 | barn rat (20 · 3 · bite), acorn boar (45 · 8 · pierce), cinder wolf (70 · 14 · bite), moss bear (95 · 20 · slash) | start (slice) |
| **Old Forest** | 15-35 | wild dog (60 · 15 · bite), black bear (120 · 22 · slash), huge spider (90 · 20 · pierce + venom), mountain lion (110 · 26 · slash) | Fighting 15 |
| **Fen and Riverbank** | 25-45 | crab (100 · 45 · crush, armoured), anaconda (160 · 30 · crush), crocodile (180 · 34 · bite) | Fighting 25 |
| **Highland Crags** | 35-60 | goblin (120 · 38 · slash), cave bug (150 · 50 · pierce), troll (260 · 40 · crush), grizzly bear (240 · 44 · slash) | Fighting 35 + Climbing 10 |
| **Deep Caves** | 50-75 | deep troll (360 · 52 · crush), ember spider (260 · 50 · burn), stone-eye (480 · 55 · crush) | Fighting 50 + a lamp |
| **The Sunderings** | 65-90 | sunder-hound (320 · 66 · bite), sunder-caller (300 · 60 · cold, casts), sunder-brute (600 · 70 · crush), sunder-warlord (900 · 80 · slash) | Fighting 65 |
| **Great Beasts** (one at a time, a long respawn) | 55-100 | the Grey Matriarch (600), the Saltmaw (1,000), the Mossback Chieftain (1,200), the Stone-eye Elder (1,600), the Sunder King (2,500) | an area's kill count |

Creature **attack** roughly equals its defense ± 8, and its **swing** is
2.2-3.5 s.

### Creature variants

Each spawn may roll a variant (our list, in the spirit of Wurm's creature
types) [tune]. The treeline has Hardy and Sickly; the others are not built:

| Variant | Weight | Effect | Loot |
|---|---|---|---|
| (none) | 60 | | normal |
| Young | 10 | −30% health and damage | less meat, lower QL |
| Hardy | 20 | +20% defense | ×1.1 |
| Wary | 8 | +20% defense | ×1.1 |
| Frenzied | 6 | +20% swing speed, −15% defense | ×1.2 |
| Sickly | 15 | −20% damage, −10% defense | ×0.9 |
| Old | 2 | +10% everything | better hide and bone QL |
| Alpha | 1 | +50% everything | double, plus a rare drop chance |

## 11. Loot and butchering

- **Slice**: each kill drops a small fixed bundle (meat, sometimes a pelt or
  bone) at a QL from the creature.
- **Homestead phase**: kills leave a **corpse**. With **auto-butcher** on,
  you spend a Butchering action on it between fights (slower overall, but
  full yields: 2-6 meat, a hide or pelt, fat, bones, horns, teeth or
  feathers, QL from Butchering skill, knife QL and the creature). The
  **corpse queue** holds 10; past that, kills give the small fixed bundle.
  Nothing is lost for being away.
- Some creatures drop **recipe scraps** (Wurm: trolls and goblins carry their
  own recipes), coins, or for Alphas and Great Beasts a rare material.

## 12. Later combat (Breadth phase)

- **Archery**: a bow opens each fight with 2-3 shots before the creature
  closes; uses arrows (Fletching).
- **Tamed companions** (Taming): one fights beside you.
- **Hunt contracts** on the notice board (`economy.md` §5).
- **Ghost Hunting** (ticket 0228), a skill of its own beside Combat: weapons
  do nothing to spirits; the player prepares candles, salt, bells and herbs
  (`skills.md` §5.2).

Siege engines and taunting were cut with their skills (Nick, 2026-12-22,
ticket 0222: "ok so we prob cut SOME").

## Where this came from

The ideas of fight modes, a focus that builds and critical hits came from
Wurmpedia *Fighting* and the fight-mode skills; when the modes open, how focus
fills and what a critical hit does are ours since ticket 0223. Also Wurm's
creature types and butchering. Melvor's auto-combat loop as the genre base. Numbers
and names are ours.

# Combat

Status: Proposed by the agent, 2026-12-19; Nick to confirm

## Nick's words

> "prob should have a piece of gear to start like a basic 1h sword & shield"

(2026-12-22, on a picture of the Combat page where a new player fights with a
carving knife. Ticket 0219: §9, *What a new player holds*. The numbers are the
agent's.)

Nick decided on 2026-12-25 that the three styles (Balanced, Aggressive and Defensive since ticket 0776) stay but have
no levels, and that Fighting may raise defense. (Ticket 0716: §2 and §3.)

The rest of this file is an agent proposal. The cost of death is design
question D04.

## Summary

Idle auto-combat like Melvor (pick an area, pick a creature, the swings
happen on timers), shaped by Wurm:

- **Your weapon's skill** does the hitting, helped by **Fighting** (which
  also keeps you from being hit) and by a **style** (Balanced, Aggressive or
  Defensive), which has no level of its own.
- A **stance** aims at a creature's weak zone.
- You take **wounds**, not hit points. Food doesn't heal; **natural healing
  and Healing** do. You **retreat** on your own before it goes badly.
- Kills leave **corpses**: butcher them for meat, hide, fat and bone, which
  feed Cooking, Leatherworking and Alchemy. Combat is part of the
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
6. If your wounds pass the **retreat line**, you step back, heal and go on
   by yourself (§7).

Each swing trains the **weapon's skill** (one for each group: a longsword
trains Swords) and **Fighting**. Fighting
grows best against creatures near your own strength; easy kills teach little
(Wurm). Each creature shows a label against you: **Easy / Fair / Hard /
Deadly**. Starting rule (ticket 0507): the word weighs the wounds a kill is
expected to cost you, as you are now, against your retreat line: under a
tenth of it Easy, under 35% Fair, under all of it Hard, else Deadly.

## 2. Your numbers

As built (ticket 0330); every number is in `tuning/combat.ron` [tune].

```
trained(s) = the weapon skill s, at least 60% of Fighting
to hit     = trained(weapon's skill) + its group ÷ 10 + Fighting ÷ 10
             + weapon QL bonus + Finesse + the style's
             versus the creature's defense
damage     = weapon damage range
             × weapon QL (×0.5 at QL 0, ×1.5 at QL 100)
             × Might × the meal × the style × the great beasts' gift
             × 1.6 on a critical hit
             × (1 − what the creature takes less of that kind + what it takes more)
defense    = 25 + 60% of Fighting + Finesse + the style's
```

A weapon never used is three fifths as good as its fighter, so a club can be
tried at Fighting 40; its skill is still gained from where it stands. Each
swing trains the weapon's skill and Fighting.

Critical hits: **7%** base. The weak zone's **+10%** waits for stances.

## 3. Fighting styles

| Style | Opens | Accuracy | Damage | Defense | Characteristics |
|---|---|---|---|---|---|
| Balanced | from the start | 0 | 0 | 0 | Quickness, a little Finesse |
| Aggressive | Fighting 5 | +5 | +20% | −10 | Might, a little Quickness |
| Defensive | Fighting 15 | −3 | −20% | +10 | Endurance, a little Resolve |

Three buttons under your side of the page. The choice is kept, and can change
in a fight: it counts from the next attack. Aggressive kills more Hard foes,
Defensive takes fewer wounds from Easy ones; neither is best everywhere.

A style has no level (Nick, ticket 0716): each stands on Fighting, so a fighter who changes
to one never used is as good in it at once. The characteristics it trains are beside those of
Fighting (Quickness, a little Endurance) and of the weapon. An old save keeps the highest of
Fighting and the three styles that were skills.

## 4. What a foe teaches

**A foe teaches up to a level** (Nick, 2026-12-24; ticket 0620): all it can to ten
levels past the one it is a match for, then less and less, and barely anything
from thirty past it on (`skills.md` §2). Each skill a fight
trains learns by its own level. At every level some foe of an open place teaches
well: the last, the backward knight, to 100.

**The page shows it as all other work does** (ticket 0671): **Skill / hr +0.41**, the Fighting
an hour of play with that creature brings the character as it is now, the waits, rests and
corpses cut included; under 0.01 it says **<0.01**. It stands on each creature of a place, with the creature itself, on a great
beast and on a camp (for the goblins still standing), and is worked out by the same sum as the
time to the next level (`combat/pace.rs`). The creature of a place with the most that isn't Deadly
is marked **Most skill**. One outgrown so far that it teaches under 40% has the words *Low skill gain*
and a link to the creature that brings the most of all open places.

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
| Wounds | taken by damage kind: blunt hits, cuts, stabs, bites, fire, frost (some creatures add venom over time) |
| Natural healing | 4 wounds a minute, in a fight too. **Worse wounds heal slower** (ticket 0773): 15% faster than that with 50 wounds or fewer, 15% slower with up to 70, 40% slower beyond |
| Dressings (Homestead phase) | auto-applies a healing cover when wounds pass a line you set; heals 10-30 by cover QL and Healing; trains Healing |
| Retreat line | **30 to 99** wounds, as the player picks, with 50, 70 and 90 suggested; 70 at first, and always against a great beast: you step back, heal to 20, and go on by yourself |
| Healing in a rest | twice as fast; a meal's Protein adds up to three times more: about 6 min 15 s from 70 to 20 with no food, 3 min 10 s on a meal of half Protein |
| Food | does **not** heal at once (Wurm); a meal high in Protein adds damage and heals wounds faster (`food-and-cooking.md`) |

**The medicine bag** (built in ticket 0342; numbers in `tuning/medicine.ron`
and on each item; all of it the agent's defaults, Nick's to change):

- **Dressings** go on by themselves when a blow brings the wounds to the
  player's line (30, 50 or 65; 50 at first) and take wounds away at once: 8
  for a bandage to 35 for the best, x0.6 to x1.4 by quality and x0.8 to x1.3
  by Healing. Then the hands are busy for 90 seconds. A badly made try, by
  skill against the dressing's level, heals half.
  They begin with nettles: one nettle is a thread, a thread a cloth, a cloth 8 to 10
  bandages, and the first three places to forage have nettles (ticket 0726).
- **Salves** go on after a kill, a retreat or a fall from 20 wounds, one at a
  time: wounds heal 40% to 150% faster for 15 minutes of having wounds.
- **Tonics** are drunk as a foe comes and last 30 minutes of fighting: swings,
  aim, defense, damage or healing. None is drunk until the player picks one.
  By hand, too, the one at work isn't drunk a second time.
- For each the player picks *the best I have*, one item or *none*. A locked
  stack is never used. When the last is gone the game says so once, and the
  fight goes on.
- Dressings and salves teach Healing. So do **callers**, people who come with a
  hurt and take a dressing or a salve. All eighteen pay in small things that are
  only for selling (ticket 0770): carved buttons, wooden combs, pewter mugs and,
  the last two, silver thimbles. The first three sell in bundles at quality 50.
  A better cure brings a better one, which sells for more, however low the
  healer's skill (ticket 0772): were it held to the skill, a good cure given by a
  beginner would sell for less than it cost. **Treating always pays**: at the level
  a patient comes, 15 later and at 99, what they give sells for at least 1.3
  times what an attempt uses, misses counted. With the time for making the cures,
  an hour of it stays in the band of all made goods. A lucky second one
  pays twice. What they pay in has a quality and no rarity.

Going back by itself is what makes idle combat last: a fight you can't win
turns into a slow loop of fight, retreat, heal, not a death spiral.

**The retreat line is the player's** (tickets 0757 and 0773; Decided: 2026-12-30 and
2026-12-31). The fight page has *Rest at* with three suggestions, and a number the player
can type, from 30 to 99. What is typed beyond those goes to the nearest. Under 30 a rest,
which ends at 20, would begin after every blow or two. There is no "never": at 100 the
character falls. The rest goes down to 20 from each of them.

| Rest at | Suits |
|---|---|
| 50 | easy and fair foes, and skill against any foe |
| 70 | hard foes: at 50 they often send the character off to an easier one |
| 90 | foes almost too strong, which 70 still loses now and then |

That holds because worse wounds heal slower: a rest from 70 to 20 takes what it would at
one pace, one from 50 is 13% shorter and one from 90 to 20 takes two thirds longer than
from 70. The bar shows the three bands under the wounds. `crates/game/tests/rests.rs` plays
nights against foes of every strength and keeps the order; 99, where the character falls
again and again, is never the best for long. A late rest also has the character go into
more camps by itself.

Everything that goes by the line goes by the one picked: the fight, active and
away; the skill an hour; the words Easy to Deadly; whether the character goes
into a camp by itself. The page shows the new forecast at once. A camp's tries
are counted as before. **A round with a great beast always ends at 70**,
whatever was picked, and so do its chance and its word: at 90 a dragon that is
an even fight would nearly always fall. Its fight says *Rests at 70*.
The bots of the balance checks keep 70.

**Too hard a foe** (ticket 0330; a great beast has its own rule, §10). Beaten back three times with no kill between,
the character goes for the first creature of that place; beaten by that one
too, for the first of the place before; only the very first creature of all
stops it. So a night is never wasted. In a fight the food with the most
Protein is eaten first.

## 8. Death (D04)

- At 100 wounds you fall. You wake at the homestead **60 seconds** later with
  90 wounds, and rest them off as any others, so that a fall is no quick way to heal
  (ticket 0773).
- **Every worn item and your weapon wear as by an hour of use** (`quality.md` §6). No items, coins or
  skill are lost.
- You go back to the fight by yourself, and rest first. A fall counts as being
  beaten back (§7), so a hopeless fight turns into an easier one.

## 9. Gear

| Slot | Covers zone | From |
|---|---|---|
| Head | High | Cloth tailoring, Leatherworking, Armoursmithing |
| Torso, Arms, Hands | Mid | same |
| Legs, Feet | Low | same |
| Main hand | | weapon (any weapon group), or a hatchet. A carving or skinning knife is a tool and no weapon (Nick, 2026-12-23, ticket 0382) |
| Off hand | | shield (one skill, Shields) |
| Neck, 2 rings | | Jewelry making (`smithing.md` §5) |

Armour takes a share off every blow by its kind. Metal armour is built
(`smithing.md` §4): three weights, six pieces each, a bonus for a whole set.
Cloth and leather come with their own trades and follow the same rule.

Armour of cloth and leather (built in ticket 0341), what a **whole set** takes
off at quality 50 [tune]. Head 15%, torso 35%, arms 12%, hands 8%, legs 20%
and feet 10% of it is each slot's. Cloth has no arms or feet, leather no hands:
the two are worn together.

| Set | Blunt hits | Cuts | Stabs | Bites | Fire | Frost | Venom | Defense |
|---|---|---|---|---|---|---|---|---|
| Nettle | 3 | 6 | 3 | 5 | 2 | 5 | 3 | +1.5 |
| Wool | 6 | 7 | 4 | 7 | 4 | 16 | 4 | +2.5 |
| Silk | 7 | 11 | 15 | 9 | 5 | 10 | 14 | +4 |
| Leather | 8 | 9 | 6 | 12 | 5 | 6 | 4 | |
| Boiled | 15 | 12 | 10 | 15 | 8 | 7 | 6 | |
| Scaled | 15 | 19 | 15 | 26 | 12 | 9 | 14 | |
| Thick | 22 | 20 | 17 | 24 | 12 | 20 | 10 | |
| **Dragon hide**, its set bonus in | 22 | 22 | 18 | 26 | 25 | 21 | 19 | not slower |
| **Dragon scale**, its set bonus in | 32 | 43 | 38 | 44 | 42 | 32 | 30 | not slower |

### What a new player holds

**Decided** (Nick, 2026-12-22, ticket 0219): a one-handed sword and a wooden
shield, both in hand from the start, QL 10 like the starting tools.

| Thing | Damage | Swing | Damage a second | Skill |
|---|---|---|---|---|
| Hatchet | 2-6 | 3.0 s | 1.3 | Axes |
| **Shortsword** | 2-6 | 2.4 s | 1.7 | Swords |
| Stone sword | 1-5 | 2.6 s (2.4 s, 10% slower) | 1.1 | Swords |

(Before quality, which all three share: ×0.6 at QL 10.) [tune]

- What is in hand is used, and isn't sold while it is. With nothing in a hand,
  the best thing owned for it is used, as tools are. The Arms page puts
  another weapon or shield in hand: "Use in fights".
- A player from before there was a sword loses nothing and is given nothing
  unasked: the Trader gives a stone sword and a rough wooden shield (QL 5) for nothing
  to who has none, and each goes in hand if that hand is empty.
- The sword is made in Smithing (Blacksmithing 6: a blade, then a handle), the
  shield in Carpentry (6: planks, nails, a handle).
- A two-handed weapon leaves the shield unused in its slot (`smithing.md` §3).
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

Six places on a path; Fighting opens each. Five creatures live in each (four at
the treeline), the first is the easiest, and a great beast is last. Each says
Easy to Deadly against you, what it hits with, what it is weak to and what it
resists (ticket 0330).

| Place | Fighting | Creatures (health · defense · damage kind) | Great beast (health), from Fighting |
|---|---|---|---|
| **The treeline** | 1 | barn rat (19 · 3 · bites), acorn boar (42 · 8 · stabs), cinder wolf (64 · 14 · bites), moss bear (86 · 20 · cuts) | |
| **Wildwood** | 15 | red deer (34 · 11 · stabs), bramble hog (34 · 14 · stabs), lynx (34 · 23 · cuts), web weaver (39 · 25 · venom), honey bear (68 · 28 · blunt hits) | Grey Matriarch (500), 26 |
| **The Fen** | 28 | marsh goose (36 · 30 · blunt hits), mire crab (42 · 30 · blunt hits), fen adder (41 · 39 · venom), bog ox (83 · 38 · blunt hits), mudjaw (80 · 45 · bites) | Saltmaw (690), 40; Cinder Whelp (555), 34 |
| **Highland Crags** | 42 | cliff ram (56 · 45 · blunt hits), scree beetle (58 · 47 · stabs), crag eagle (47 · 57 · cuts), snow cat (61 · 60 · cuts), cairnback (131 · 58 · blunt hits) | Mossback Chieftain (1,060), 54; Hollow Whelp (705), 48; Cinder Dragon (1,350), 58 |
| **Deep Caves** | 56 | cave cricket (56 · 66 · bites), eyeless hound (77 · 67 · bites), ember newt (75 · 71 · fire), glass spider (75 · 79 · venom), pillarback (117 · 75 · blunt hits) | Stone-eye Elder (1,030), 68; Rime Whelp (905), 62; Hollow Dragon (1,480), 72 |
| **The Sunderings** | 70 | split stag (81 · 82 · stabs), shard wasp (70 · 90 · venom), pale wolf (102 · 91 · frost), stonehusk (132 · 92 · blunt hits), backward knight (104 · 98 · cuts) | Sunder King (2,460), 84; Rime Dragon (2,740), 89 |

**Weapons and kinds.** Shells and stone take 30 to 45% less from a blade and 15
to 25% more from blunt hits. A club and a sharpened spear come from
the carpenter's bench (Carpentry 7 and 10), so a fighter has one of each kind.

Each kind of damage has one name everywhere: cuts, blunt hits, stabs, bites, fire,
frost, venom (ticket 0720). A creature's facts say how much more or less it takes
of cuts, blunt hits and stabs. Under the kind of the weapon in hand, a marked line
says what that weapon does to it, with armor it ignores counted in.

### Great beasts

A great beast has a name, and far more health than one bout takes. They come by
themselves (ticket 0333; before, each opened after a number of kills):

- **One at a time.** The next turns up 24 to 60 hours of game time after the last
  is gone, whatever the character does. The first comes 6 to 18 hours after
  Fighting is high enough for any. [tune]
- **It stays 72 hours of game time**, never less than 12 after its last bout, and
  as long as it is fought. A closed game counts no more than the longest time
  away does.
- **Which one**: one that Fighting is high enough for, out of the half not seen
  for the longest. The same one never comes twice in a row once there are two.
- **It waits for the player.** The character never goes for it by itself. One
  click starts the fight, which goes on through every rest. It is an errand: won
  or lost, the character goes back to what it did before, its work or its hunt. From
  nothing it hunts on in that place.

It keeps its wounds while the character rests, and heals 1% of its health a
minute; left for over an hour it is whole again. **What it keeps is what it had
when it last struck**: leaving a fight before it strikes undoes what the character
did, so fleeing and coming back never wears one down. A bow is shot at one that
is hurt only after a rest.

**Ten rounds** (ticket 0621). A round ends when the beast beats the character back.
After the tenth the fight is lost. Then the beast is whole again and stays its time, so
it can be tried again in better gear. Nothing is lost but the wear, and the night
goes on with other work. Leaving while the beast stands costs the round, however it
is left (ticket 0623), so stepping back by hand wins no more than ten. Leaving wins
back no rounds until the beast is left for an hour.

**Gear decides** (Nick, 2026-12-24: "gear should matter yes"). Wins in a hundred of a
fighter of the level it turns up from, with a meal eaten:

| Great beast | Poor gear | Ordinary gear | Good gear |
|---|---|---|---|
| Grey Matriarch | 100 | 100 | 100 |
| Cinder Whelp | 72 | 100 | 100 |
| Saltmaw | 60 | 100 | 100 |
| Hollow Whelp | 60 | 100 | 100 |
| Mossback Chieftain | 32 | 100 | 100 |
| Rime Whelp | 25 | 100 | 100 |
| Stone-eye Elder, Sunder King | 0 | 100 | 100 |
| **Cinder Dragon** | 0 | 47 | 100 |
| **Hollow Dragon** | 0 | 57 | 100 |
| **Rime Dragon** | 0 | 45 | 100 |

Poor is mail, sword and shield of iron at a quality of 40% of the level. Ordinary is
the metal of the level at 70% of it, good the same at 110%. Without a meal each is
about a grade worse, as a rest takes twice as long and the beast heals through it. A
bag of dressings is worth about a grade.

The Great beasts tab says before the fight the **chance to win**, the rounds left, and
up to three things that **would help**, the most first: armor against its kind of
blow, a better weapon, a better shield, a meal with Protein, dressings. The chance is
worked out from the numbers the swings roll with, the strikes of a tamed beast
beside you included, and is within about 20 of what comes of it. Arrows are left out,
so an archer does a little better than told. Each thing that would help is a link to
where it is had: gear to the best of its kind that can be made now. How much a thing would help goes by how
far what you have is below your level. The words Easy to Deadly go by it for a great beast.

**The fight is on that tab** (ticket 0706; Nick, 2026-12-25), so a fight with a great beast
never has to be run from two tabs, Places and Great beasts.
From Fight until it ends the tab has the panels Places has of any other fight: the two
fighters, styles, food, Flee, drops and log. Beside them stand the chance to win, the
rounds left, how long the beast stays, what it pays and what would help. Between rounds
it says which round comes next, how long the rest takes, whether corpses are butchered
meanwhile, and what the character goes back to after a win or the last round. Places
says only that the fight is on the other tab, with a button that goes there. The beast's
row on Places always leads to its tab.

Better gear also makes every other creature cost less at every level, which a test
checks over all of them.

Beaten, it leaves its trophy (locked, so it isn't sold by accident) and a great
corpse, and pays 15c to 12s. All of it together is worth half to twice an hour of the best work of
its level (`economy.md` §2). The first win over each gives **2% more damage for
good**, dragons defense in its place.

**Dragons** (ticket 0334) are six of the eleven: three young ones, the whelps, and
three grown. The Cinder ones burn, the Hollow ones hit with venom, the Rime ones with
cold, which metal hardly stops. The first win over a whelp gives **1 defense** for
good, over a grown one **2**. A whelp leaves 5 to 7 **dragon hide**, a grown one 8
to 12 **dragon scale**; a miss at the bench never uses any up.

| Armor | Made of | Trade and levels | For |
|---|---|---|---|
| Dragonhide, six pieces | 12 hide, two whelps | Leatherworking 61 to 84 | the later dragons: more blows get through than through plate, and no swing is slower |
| Dragonscale, six pieces | 24 scale, about three dragons | Armorsmithing 60 to 80 | the best there is: about 20% more kills an hour than sky steel plate in the Sunderings |

**Blood** (ticket 0395): every great beast leaves a vial of its blood, a grown dragon
two. A vial, salt and a herb make one **elixir** (`draught` in the data) at Alchemy 30 to 75, and a miss uses
up nothing. Drunk, it makes one skill count as **8 higher** through the next **12 hours
of work in that skill**: more success and better quality. It waits while anything else
is done. One is at work at a time; more of the same adds its time, another kind takes its
place, which is asked first. A rare elixir lasts half as long again, a Masterwork
twice, a Fabled one three times as long.

| Blood of | Alchemy | Helps |
|---|---|---|
| Grey Matriarch | 30 | Woodcutting |
| Cinder Whelp and Dragon | 36 | Cooking |
| Saltmaw | 42 | Fishing |
| Hollow Whelp and Dragon | 50 | Alchemy |
| Mossback Chieftain | 55 | Digging |
| Rime Whelp and Dragon | 62 | Carpentry |
| Stone-eye Elder | 68 | Mining |
| Sunder King | 75 | Weaponsmithing |

A great corpse holds a **wishbone** one time in ten: it makes one single thing a tier
rarer (`quality.md` §7).

Nothing a great beast leaves is ever left behind for want of room.

With none here the tab says only when the next one may come, that it comes whatever the
character does and that a notice tells of it. The rules of the fight stand with a beast that is
here (ticket 0671). The Camps tab does the same. Both take their times from the tuning.

The Great beasts tab shows the one that is here, with its health, the chance to
win, how long it stays and about how long it takes to beat as you are, and all the others with the
level each turns up from. A toast tells of one that comes and stays until it is
read, the place's picture on the path has its face, and Combat is marked New
until the tab is looked at.

### Creature variants

Built (tickets 0301, 0330, 0310): four foes in nine come plain, the others in a
condition, whose word is on the foe's side of the page; the pointer over it
tells what it changes [tune].

| Condition | One foe in | Changes | Loose drops |
|---|---|---|---|
| **Hardy** | 7 | +20% defense | a little more |
| **Sickly** | 9 | −20% damage, −10% defense | a little less |
| **Young** | 12 | −25% health, −10% damage | a little less |
| **Old** | 11 | +25% health, attacks 10% slower | a little more |
| **Wary** | 17 | +15% defense, −10% damage | the same |
| **Frenzied** | 22 | attacks 20% faster, −10% defense | a fifth more |
| **Alpha** | 95 | +50% health and damage, +10% defense | twice all of it, and its ear, which sells well |

The average foe is as strong as with the first three alone, within 3%, so no
place got harder. Great beasts come in no condition.

## 11. Drops and butchering

Built in ticket 0330.

- A kill leaves a **corpse**, at a quality from its place, and now and then
  something loose. There are 13 kinds of corpse, shared by the creatures.
- Corpses are kept with the food: they take no bank slot and never spoil, and
  any number may wait.
- **Butchering** a corpse gives all it has at once: meat, hide or pelt, fat,
  bone, sinew, horn, silk, venom, shell, feathers. The skill and the corpse's
  quality bound the quality; the **carving knife** helps. A miss costs the time
  and keeps the corpse.
- The character butchers **between fights** and all through a rest, unless the
  switch on the Butchery page is off. After a kill it cuts one corpse, and one more
  while any waits, so what it missed and what lay there before go down by
  themselves (ticket 0654). A corpse with under a 25% chance is
  left for when the skill is higher. **Butcher all** goes through every kind that waits.
- The Combat page counts what was butchered in the fight and what waits, a time
  away included. The away report says how many corpses of each kind were cut, how
  many wait and what came of them.
- A drop with no room is left behind, which is said once, and the away report has
  how many of each; the fight goes on.
- Butchery opens at Fighting 2. Its page lists every kind of corpse, held or not.

## 12. Later combat (Breadth phase)

- **Archery** (built, ticket 0328, `wood.md` §6): a bow opens each fight with
  two or three shots before the creature closes; uses arrows (Bowcraft).
- **A tamed beast** fights beside you ([`ranch.md`](ranch.md) §8).
- **Ghost Hunting** (ticket 0228), a skill of its own beside Combat: weapons
  do nothing to spirits; the player prepares candles, salt, bells and herbs
  (`skills.md` §5.2).

Siege engines and taunting were cut with their skills (Nick, 2026-12-22,
ticket 0222: "ok so we prob cut SOME").

## 13. Bounties

Built and then removed in ticket 0331. They were three tasks at a time, each to
kill some of one creature for coins: too close to Slayer. Nick, 2026-12-23:
"we're not basing the content on melvor mostly the display and impl. the content
is wurm based so make our combat more like wurm". The great beasts (§10) stay,
and pay as before.

## 14. Goblin camps

Built in ticket 0332. Now and then, while hunting, the character finds a goblin
camp: a set of defenders to beat one after another, and chests for who does.

**Finding one.** From Fighting 5. A clock runs while the character fights, its
rests too, and stands still in a camp, dead and at other work. The first comes
after 1 to 2 hours of it, each later one after 3 to 7. The camp is where the
character fights just then. The clock is not shown. There is one camp at a time;
it never runs out, and the next one found takes its place.

| Strength | Comes | Defenders | They have | Chests |
|---|---|---|---|---|
| Small camp (the first ever) | 55% | the least of the place | | 1 |
| Camp | 35% | the most of the place | +15% health, +3 defense | 2 |
| Stronghold | 10% | the most and 3 more | +30% health, +15% damage, +5 defense | 3 |

| Place | Defenders | Chief (health · attack · defense) | Teach Fighting |
|---|---|---|---|
| The treeline | 4 to 6 | 71 · 18 · 14 | × 1.25 |
| Wildwood | 5 to 7 | 71 · 40 · 24 | × 1.25 |
| The Fen | 6 to 8 | 93 · 50 · 41 | × 1.25 |
| Highland Crags | 7 to 9 | 147 · 59 · 57 | × 1.5 |
| Deep Caves | 7 to 9 | 177 · 68 · 76 | × 2 |
| The Sunderings | 8 to 10 | 230 · 80 · 95 | × 2.5 |

**Clearing it.** Before its next foe the character goes in by itself, live and
away alike, if a kill of the chief would cost it no more than 66% of its
retreat line; else it hunts on and this is asked again before each foe. With the
gear of the place's first level that is 4 to 8 levels after the place opens for a
small camp, 8 to 12 for a camp and 12 to 16 for a stronghold; then it clears nearly every one. A switch on the Camps tab turns that off. It never
leaves a great beast for a camp. A defender that fell stays fallen, through rests,
a death and other work; the chief comes last. Then the hunt goes on as it was.

**Clear** sends the character in from whatever it does. From other work the camp
is an errand: that work goes on after it. From nothing, it hunts on in that place.

**Too strong.** Beaten back 3 times with no kill between, or 6 times in all, it
gives the camp up, which is no defeat of the hunt. It goes in again by itself once
the chief would cost it no more than half of its retreat line and three quarters of
what it did then, so every try is at better odds than the last. A camp the player
had it leave it goes into only when asked. When a new one takes the place of a camp
that was too strong, the away report says so.

**Roles** (ticket 0312). One more to a place, and every place has those before it. A
camp has at least one of each kind there is in its place. They come in the order
shield, healer, the others, brute, chief.

| New in | Role | What it does |
|---|---|---|
| The treeline | fighter | tougher than most of the place |
| The treeline | thrower | burns, from very little to a lot |
| Wildwood | shield | blocks 25% of the blows that hit it, and takes 30% less from a blade |
| The Fen | healer | weak; while it stands behind, the goblin in front gets 1% of its health back at each of its own swings. Two give no more than one |
| Highland Crags | brute | slow and heavy; its critical hits hold your next swing back 1.5 s |
| Deep Caves | poisoner | quick, with venom |
| all | chief | the strongest |

No role draws luck of its own, and the threat words count what it does.

**Only from camps** (ticket 0312). Beside the rest a chest may hold one of these: 1 time
in 8 from a small camp, 1 in 4 from a camp, always from a stronghold, which has the better
metal of its place.

| Thing | Use |
|---|---|
| Goblin cleaver, spear, maul (iron to sky steel) | 5% more damage than our broadaxe, spear and maul of the metal. Upgraded, never made |
| Mending stone | a dressing for about 45 wounds, which anyone can use |
| Goblin brew | a tonic: 10% more damage, 3 less defense at quality 50 |
| Goblin stew | a dish with full Protein |
| Goblin banner, tent, torch stand | at home: swings, gathering or making up to 2% faster by quality, 2.6% for a Fabled one |

**Chests** lie beside the treasure caskets: no bank slot, no limit, no hurry. Each
has money, two of the goods a fighter and his crafts use at that level, and one in
eight a map, whose trail starts as a casket's does. A chest is worth, on average, 0.6
to 1.4 times the treasure casket of its level.

**Where it shows.** The fight is whole on the Places tab, as most camps are entered in
the middle of a hunt there. Clear on the Camps tab goes to it, what comes after the camp
stands over the defenders, and the Camps tab has only a button to the fight meanwhile
(ticket 0706). The Camps tab of the Combat page, with a padlock until Fighting 5; a mark
on the camp's place; the defenders in the creatures' place while the character is
in it; a line over the creatures while a camp waits there or a chest is held; a mark
on Combat in the menu. What only camps give has a card of its own as it is found
([`ui.md`](ui.md)).

## 15. Traps

(ticket 0737) A trap is made at the forge (Smithing page, Traps, by Blacksmithing) and used in a fight. There are
three kinds, each in iron, steel and sky steel:

| Kind | What it does as the creature comes |
| ---- | ---------------------------------- |
| Spike trap | Takes a share of its health, at most 30%: it never kills. |
| Jaw trap | Makes each of its attacks take longer, for the whole fight. |
| Net trap | Makes its first attacks miss. |

- **Quality**: a trap does 50% plus its quality of what it does at quality 50, as cures do.
- **A share, not a number** (ticket 0777; Decided: 2026-12-31): spikes that took so many wounds did next to nothing to a
  strong creature. At quality 50 they take 18% in iron, 21% in steel and 24% in sky steel. **Of a great beast they
  take a tenth as much**: its health is many times larger, and it meets a trap a round. The menu says the wounds for the creature in
  view (the one that is fought, or the great beast that is there), else the share, as the item and the Almanac do.
- **Each is the best at something**: a net keeps off the most wounds in a short fight, jaws in a long and hard one, and
  spikes make a long one the shortest. Jaws make attacks 19%, 26% and 38% slower. A trap of the player's level takes a
  tenth off what a kill of a Fair or a Hard creature costs, in time or in wounds; an iron net in a long fight, 9%.
  What each takes off a kill in `tests/traps.rs`, in time / in wounds:

  | Fighter, metal | Creature | Spikes | Jaws | Net |
  | -------------- | -------- | ------ | ---- | --- |
  | 12, iron | Fair | 12% / 12% | 8% / 13% | 11% / 15% |
  | 38, steel | Fair | 18% / 19% | 17% / 20% | 34% / 40% |
  | 78, sky steel | Fair | 33% / 33% | 31% / 38% | 34% / 41% |
  | 12, iron | Hard | 13% / 14% | 12% / 14% | 7% / 9% |
  | 38, steel | Hard | 22% / 22% | 20% / 23% | 15% / 19% |
  | 78, sky steel | Hard | 34% / 34% | 29% / 37% | 14% / 18% |

- **The slot** holds one kind, or none. Each creature that comes uses up one, the best of the stack first, before any
  arrow flies. A locked stack and a rare trap are never used. When the last is gone the fights go on, and the kind
  stays picked for when there are more.
- **The setting** says for which creatures: All fights, Fair and up, Hard and up, or Deadly only. It is the fight
  page's own word for the creature, worked out by the same function (`combat::threat`), with no trap counted.
- **Great beasts** take a trap as any creature does. One that is hurt is met with a trap only after a rest, as with
  arrows.
- **Camps**: each defender is a fight of its own. A shield, a healer and a brute do what they do in a trap too.
- **On the page**: two menus under the character's bars, on Places and Great beasts alike: the trap (No trap, or
  each kind held with what it does at its quality, its quality and how many there are) and the fights it is for. With no
  trap at all the first leads to where traps are made, and so does the last row of its menu. The foe has what it is in
  across its picture (`Snared: 14% slower`), and the log says it once.
- **Forecasts**: a great beast's chance to win and the time it takes count a trap a round, as long as they last. So do the word
  for how strong a creature is and its Skill / hr, with the trap that would be used for it: a spike's wounds are none the
  player has to deal, and less wounds mean less rest. Where the trap changes the word, the trap's picture is beside it and
  its hint says what it is without (`Hard without a trap`). The setting alone goes by the word without a trap, or it would
  switch itself off.
- **Great beasts** of the player's level fall in 70% of the time with jaw traps, 93% with nets and 92% with spikes: a
  trap that lasts is worth the most in a long fight.
- **Balance**: over the fighters of `tests/traps.rs` a trap of the player's level takes 19% (nets) to 28% (jaws) off what a kill
  of a hard creature costs. A Deadly one stays Hard at least.
- Traps have no limit but how many there are.

## Where this came from

The ideas of fight modes and critical hits came from Wurmpedia *Fighting* and the
fight-mode skills; when the modes open and what a critical hit does are ours since
ticket 0223. Also Wurm's
creature types and butchering. Melvor's auto-combat loop as the genre base. Numbers
and names are ours.

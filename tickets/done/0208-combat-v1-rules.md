---
id: "0208"
title: Combat v1 (rules)
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0205"]
nick_input: none
completed: 2026-12-19
---

# 0208 — Combat v1 (rules)

## Context

Combat is idle auto-combat: a swing is a skill check with the weapon
skill against the foe's defense, the foe swings back, wounds heal over
time, kills roll loot
([`docs/architecture.md`](../../docs/architecture.md) §10.5, §9.3, §8;
[`docs/design/combat.md`](../../docs/design/combat.md)). The slice is
Normal mode, no armour slots, fixed raw drops and natural healing only,
in one area with four creatures.

## Nick input

None. Death uses the default of ticket 0005 (D04): gear damage only,
coins and items kept, numbers in `tuning/combat.ron`.

## Scope

**In** (build plan T15): `combat/{mod,swing,spawn,loot}.rs`: `Engage`,
`Flee`, Normal mode, swings as checks (§10.5), foe swings, wounds and
natural healing (`body.rs` wounds/heal part + its `HOOKS`), auto-flee,
kills, loot rolls, fixed raw drops, respawn, death (`Dead` timer, gear
damage per D04), prefixes; creature/area/prefix kinds resolve fully;
tests and a 24 h combat bench seed.

**Out (do not do):**
- Aggressive/Defensive modes, armour, shields, auto-heal, corpses as
  instances and butchering (T24); focus and stances (T47); the page (0407).

Files touched: `crates/rules/src/{combat/**,body.rs}`,
`crates/rules/src/content/kinds/{creature,area,prefix,loot}.rs`.

## Implementation steps

1. Content kinds: `creature`, `area`, `prefix`, `loot` resolve fully
   (§6, §11.2 examples); `CombatTuning` (`flee_at`, death timer, gear
   damage on death, respawn).
2. `combat/mod.rs`: `Fight`, `Foe`, `FightMode::Normal`; `FightCmd::
   Engage { area, creature }`, `Flee`; `Activity::Fighting`; the
   activity's hooks fire swings in the `work::HOOKS` slot of `ORDER`.
3. `combat/swing.rs`: a swing draws `Draws<4>` from `rng.combat`; hit
   chance from the weapon skill (+ Fighting / divisor) vs the foe's
   defense through the §9.3 check; damage from the weapon range × QL ×
   Might, crit ×1.5; trains the weapon skill, Normal fighting and
   Fighting (parent). Foe swings add wounds.
4. `combat/spawn.rs`: pick the next foe by weight (`Draws<2>` from
   `rng.world`), prefix by weight; respawn timer.
5. `combat/loot.rs`: `rolls` × `Draws<2>` from `rng.loot`, `nothing`
   weight, `always` rows, fixed raw drops into the bank.
6. `body.rs` wounds/heal part: `wounds`, `heal: Every` (natural healing),
   its `HOOKS`; auto-flee checked synchronously after a foe swing;
   death → `Activity::Dead { timer }`, gear damage, `Stopped { Died }`.

Estimated size: about 1,500 changed lines.

## Acceptance criteria

- [x] Engaging the woodland area with a hatchet kills rats, gains Fighting, Normal fighting and the weapon skill, and fills the bank with drops.
- [x] Auto-flee stops the fight at `flee_at`; death sets `Dead`, damages gear and keeps coins and items.
- [x] A swing draws exactly 4, a loot roll 2 per roll, a spawn 2.
- [x] Split invariance and away = live hold in combat (the existing properties, run with a fight).
- [x] A 24 h combat seed exists for the bench (0601).
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: swing check goldens; loot roll goldens; flee and death thresholds.
- Property: split invariance and conservation with a fight running.

## Completion notes

**What was done**

- `combat/mod.rs`: `FightCmd::{Engage { area, creature }, Flee}`,
  `FightMode::Normal`, `Fight { area, pick, mode, swing, foe, between }`,
  `Foe`, `CombatEvent` (`Spawned`, `Swung`, `Struck`, `Killed`, `Fled`,
  `Died`), `RawCombat` -> `CombatTuning` (resolved: the Fighting and
  Normal fighting skills by id, defense, gain, crits, `ql_damage`,
  `flee_at`, death's length and gear damage, the wounds after death,
  `plain_weight`, `drop_ql`; a 0 flee line and a crit multiplier below 1
  are content errors). `engageable` (unknown ids, a creature not in the
  area, dead, area requirements, at the flee line, no weapon) and
  `engage` (the first foe at once). `weapon`: the main-hand weapon, else
  the best owned weapon like tools. The fight's clocks
  (`next_due`/`elapse`/`fire`) run in the activity's slot: `work::HOOKS`
  hands a fight to them. Per firing: the next foe comes; else the
  character swings (a kill ends the foe's turn); then the foe swings, and
  death (100) then the flee line are checked synchronously. Kills count,
  roll loot, and start the respawn wait; a drop with no room stops the
  fight with `BankFull`. Death: `Activity::Dead { timer }`, the weapon and
  worn items take `death_damage` (D04; a break leaves the bank), wounds
  set to `wounds_after_death`, `Stopped { Died }`; coins, items and skill
  kept. `Fight::{to_dto, from_dto}` save a fight (`FightDto`).
  `bench_fight(content, seed)`: the bench's day of combat (every skill
  and characteristic at least 50, the first area's first foe).
- `combat/swing.rs`: `Swing` (eff, defense, hit, crit, damage range,
  multipliers, steps) planned by `character` and `foe` (the numbers the
  page will show) and `Swing::roll` from `Draws<4>` of `rng.combat`
  (hit, damage, crit, spare). Hit through the action engine's own
  `check::chance`; damage x `ql_damage` x Might x (1 - armour), x1.5 on a
  crit, one floor. Each of the character's swings trains the weapon
  skill and Normal fighting by `gain::per_attempt` (their parents,
  Fighting and the weapon group, through `gain::award`).
- `combat/spawn.rs`: `Draws<2>` of `rng.world`: the creature by the
  area's weights (or the picked one), the prefix against `plain_weight`.
- `combat/loot.rs`: `rolls` x `Draws<2>` of `rng.loot`: a row against
  the `nothing` weight (divided by the prefix's `loot_bonus`), its count
  and quality; `always` rows from the first roll's count draw; stacks as
  `Got`, instances as `Made`, counted in `Stats`.
- `body.rs`: `wounds`, `heal` (natural healing: `heal_by` every
  `heal_every`, only while wounded) and its `HOOKS`; `body::wound`.
- Shared files, one change each: `work/mod.rs` (the fight arms), `sim.rs`
  (`legal_commands` engages each open area), `state/mod.rs` (`Stats`
  `kills`, `deaths`), `away.rs` (the report folds kills and deaths),
  `save/dto.rs` (`BodyDto` wounds and heal, `ActivityDto.fight`,
  `StatsDto` kills and deaths, `Loader::area`), `content/kinds/tuning.rs`
  and `content/mod.rs` (the combat part resolves), `fixtures.rs` (the
  hatchet a weapon, the hatchet, Fighting and Normal fighting skills, a
  combat part). Public content: `tuning/combat.ron` (stand-ins).
- Tests: `tests/combat.rs` (the acceptance run, swing goldens, the first
  blows of a seed frozen, loot goldens, draw counts for swings, loot
  rolls and spawns over half an hour, the flee line, death, a fight to
  the death, natural healing, refusals, one creature, a fight saved and
  loaded mid-swing, a day of combat); `tests/props/fight.rs` (split
  invariance, away = live with kills and deaths adding up, conservation
  across kills, drops, deaths and broken gear; half the cases on content
  where the character dies); the game's `tests/it/combat.rs` (the
  woodland edge with the starting hatchet on the game's own content);
  a `v1_in_combat` golden save, the other fixtures rewritten (unfrozen).

**Deviations**

- `Body.heal` is a `Countdown`, not an `Every`: the time loop fires a
  clock when its `next_due` is 0, which an `Every` never is. It runs only
  while there are wounds. One rate in and out of fights (the design's
  in-fight trickle is left to tuning later).
- `Fight` holds `foe: Option<Foe>` and a plain `between` (rather than a
  foe and an optional wait), and a `pick`; focus, stance and auto-heal
  are left to T47/T24. Architecture §10.4/§10.5 updated.
- Until T18's `Mods`, combat folds its own sources (prefix modifiers,
  characteristics' `per_point` `Damage` and `Defense`).
- The character's defense is `tuning.combat.defense + Fighting / 10`
  plus Finesse through its `per_point`; swings cost no stamina and wear
  weapons only on death (D04); both are tuning or T24 work.
- Rules text keys (`stopped.fled`, `stopped.no_weapon`,
  `refused.no_weapon`, `refused.too_wounded`, `refused.not_fighting`,
  `refused.not_in_area`) are named in `combat`; their English comes with
  the combat page (0407), as the earlier rules keys do.
- No `play.ron` change: the ticket names none, and the combat page is
  0407's.
- GDD: `private/docs/gdd/` holds no GDD yet, so nothing to update; the
  design is `docs/design/combat.md`.

**Engine gaps**

None.

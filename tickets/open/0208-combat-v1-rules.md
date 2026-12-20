---
id: "0208"
title: Combat v1 (rules)
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0205"]
nick_input: none
completed:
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

- [ ] Engaging the woodland area with a hatchet kills rats, gains Fighting, Normal fighting and the weapon skill, and fills the bank with drops.
- [ ] Auto-flee stops the fight at `flee_at`; death sets `Dead`, damages gear and keeps coins and items.
- [ ] A swing draws exactly 4, a loot roll 2 per roll, a spawn 2.
- [ ] Split invariance and away = live hold in combat (the existing properties, run with a fight).
- [ ] A 24 h combat seed exists for the bench (0601).
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: swing check goldens; loot roll goldens; flee and death thresholds.
- Property: split invariance and conservation with a fight running.

## Completion notes

*(Filled in by the session that completes the ticket.)*

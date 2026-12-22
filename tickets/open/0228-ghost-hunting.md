---
id: "0228"
title: Ghost Hunting, a skill of our own
type: feature
milestone: M2 All skills
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0222"]
nick_input: decision
completed:
---

# 0228 — Ghost Hunting, a skill of our own

## Context

Exorcism became this (Nick, 2026-12-22, "Go ahead"): places that are haunted at
night. Swords do nothing to spirits, so the player prepares candles, salt, bells
and herbs. Each kind of ghost has a weakness of its own, and the rewards are
found nowhere else. It is combat for people who like crafting. The second of the
three, after Roadbuilding (0227); neither needs the other.

The skill's id, name, sentence and hidden page are in the content since ticket
0222 (`content/tree/`). Design: [`skills.md`](../../docs/design/skills.md) §5.2;
order: [`ROADMAP.md`](../../docs/ROADMAP.md).

## Nick input

**Decision**, asked before building with the `ask-nick` skill, all at once. He
may say "defaults".

1. When is it night? **Default:** the game has no clock of its own, so a hunt is always at night: starting one is going out after dark.
2. How does a hunt go? **Default:** pick a haunted place, pack up to four things, and the hunt runs by itself; each thing packed is used up by the ghosts it works on.
3. How does the player learn a weakness? **Default:** by trying: a thing that works is written down for that ghost, for good.
4. What happens when a hunt fails? **Default:** the ghost drives you home, what was used is lost, and nothing else.
5. How many ghosts and places first? **Default:** two places and five ghosts.
6. What are the rewards? **Default:** ghost-only materials for charms worn for a small bonus, and tales for Storytelling.
7. Who takes a curse off cursed things from the Sunderings, now that there is no Exorcism? **Default:** this skill, when the Sunderings are built.

## Scope

**In:**
- Rules: haunted places, ghosts with a weakness, the pack, a hunt as an activity.
- The page: the places, the ghost faced, what is known of it, the pack.
- Candles, salt, bells and bundles of herbs, each made at a page that exists.
- The first rewards.
- The GDD part named in the criteria, and `docs/design/skills.md` §5.2 with his
  answers.

**Out (do not do):**
- The fights of the Combat page: no weapon, armour or shield counts here.
- The Sunderings and cursed things.

## Implementation steps

1. The hunt as an activity in `crates/rules`, its checks on `SimRng`, its log like a fight's.
2. The content kinds: haunted places and ghosts.
3. The things to prepare and what makes them.
4. The page and its painter.
5. The guide's text and a `play.ron` scenario.

Estimated size: about 2,000 changed lines (code, tests, docs, this file). If
the answers make it bigger, split it first: the rules and a plain page, then
the picture and more content.

## Acceptance criteria

- [ ] Weapons and shields change nothing in a hunt.
- [ ] The right thing works on its ghost and the wrong one doesn't, and what worked stays known.
- [ ] A failed hunt costs what was used and nothing else.
- [ ] GDD parts 01 and 03 describe it.
- [ ] Away time plays the same as live time.
- [ ] A save from before the ticket loads.
- [ ] The pacing bots show no other skill slower than before.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: a weakness met and not met; a hunt with an empty pack; what is known is kept.
- Property: a hunt never uses more than was packed.
- Scenario: pack, hunt, and see the ghost's weakness written down.

## Completion notes

*(Filled in by the session that completes the ticket: what was done, deviations,
follow-up tickets created, notes for Nick.)*

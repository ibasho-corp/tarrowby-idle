---
id: "0229"
title: Storytelling, a skill of our own
type: feature
milestone: M2 All skills
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0222"]
nick_input: decision
completed:
---

# 0229 — Storytelling, a skill of our own

## Context

Preaching became this (Nick, 2026-12-22, "Go ahead"): gather a crowd by the fire
and tell tales. Stories are collected while playing, from ruins, big fights and
rare finds; better ones draw more people. Listeners leave gifts and give a small
bonus for a while. It is tied to no religion. The last of the three, after Ghost
Hunting (0228); it needs neither of the others, and takes tales from them once
they are built.

The skill's id, name, sentence and hidden page are in the content since ticket
0222 (`content/tree/`). Design: [`skills.md`](../../docs/design/skills.md) §5.2;
order: [`ROADMAP.md`](../../docs/ROADMAP.md).

## Nick input

**Decision**, asked before building with the `ask-nick` skill, all at once. He
may say "defaults".

1. Where do the first stories come from? **Default:** rare finds, a first kill of each creature, and whole-ten levels; ruins once Archaeology is built.
2. Is a story used up? **Default:** no, but a crowd tires of it: one told again within a day draws half as many.
3. What do listeners give? **Default:** coins and small goods by the size of the crowd, and a bonus: 5% more skill gain for an hour of work.
4. Is it work like the rest, or once a day? **Default:** work like the rest: a telling takes a few minutes, and the tiring of stories keeps it from being the only thing to do.
5. How much of a story does the player read? **Default:** a title and one or two plain sentences.

## Scope

**In:**
- Rules: stories as things found and kept, how fresh each is, the crowd, the
  gifts, the bonus for a while.
- The page: the stories found, the fire, the crowd, what is left.
- About twenty stories to find, titles and sentences in the private files.
- The GDD part named in the criteria, and `docs/design/skills.md` §5.2 with his
  answers.

**Out (do not do):**
- Deities, faith and the Shrine.
- Visitors who stay, and contracts.

## Implementation steps

1. The stories found in the state, given by events that exist (a rare find, a first kill, a level).
2. The telling as an action whose crowd and gifts come from the story and the skill.
3. The bonus through the buffs a meal uses.
4. The page and its painter.
5. The guide's text and a `play.ron` scenario.

Estimated size: about 2,000 changed lines (code, tests, docs, this file). If
the answers make it bigger, split it first: the rules and a plain page, then
the picture and more content.

## Acceptance criteria

- [ ] A story is found once, by doing what its row says.
- [ ] A better story and a higher skill draw a bigger crowd; a tired one a smaller.
- [ ] The bonus shows in the header while it lasts, and runs only while working.
- [ ] GDD part 01 and part 04 describe it.
- [ ] Away time plays the same as live time.
- [ ] A save from before the ticket loads.
- [ ] The pacing bots show no other skill slower than before.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: finding a story once; the crowd by story, skill and freshness; the gifts.
- Property: a crowd is never bigger than its cap.
- Scenario: find a story, tell it, and see the crowd and its gifts.

## Completion notes

*(Filled in by the session that completes the ticket: what was done, deviations,
follow-up tickets created, notes for Nick.)*

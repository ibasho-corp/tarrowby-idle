---
id: "0671"
title: A fight tells its skill an hour
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0620"]
nick_input: decided 2026-12-25
completed: 2026-12-25
---

# 0671 — A fight tells its skill an hour

## Context

The Combat page told in words how much a creature still teaches ("Teaches little"). All other work
shows its Skill / hr.

## Nick input

The words go: low skill gain, or the skill an hour as everywhere else.

## Scope

**In:** Skill / hr on every creature of a place, on the creature fought or pointed at, on a great beast
and on a camp, by the sum that tells the time to the next level; the best of a place marked; "Low skill
gain" with a link to a better one; every other text in which a thing does what a person does; the
Great beasts and Camps tabs with none there.

**Out:** what a fight teaches.

## Acceptance criteria

- [x] The number is what a fight brings, within a quarter, for a fighter of each place on every foe there.
- [x] Every creature of the content has it, at every level.
- [x] No text has a thing do what a person does.
- [x] With no great beast or camp there, the tab says when one may come, by the tuning's own numbers.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `tests/lessons.rs`: `the_skill_an_hour_told_is_what_a_fight_brings`.
- `tests/it/great.rs`: `every_creature_tells_the_skill_an_hour_of_it_brings`.
- `tests/it/names.rs`: `no_text_has_a_thing_do_what_a_person_does`.
- `tests/it/sheets.rs`, `tests/it/camps.rs`: the two tabs with none there.

## Completion notes

The sum was there for the time to the next level (`combat/pace.rs`); it now takes any foe, counts the
tamed beast's strikes, the corpse cut after a kill, the blocks of a shield and the prefixes a foe may
come with, and no longer rounds a swing's gain down. Without the prefixes it told a fighter at 95 up to
38% too little: hardy foes teach more there. Now it is 79% to 99% of what the fights of the test bring. The time to the next level gets
all of it too.

"Every few days" was not exact: the first great beast comes 6 to 18 hours after it may, each next one
1 to 2.5 days after the last is gone. The tabs now read these from the tuning.

The review: a skill an hour under 0.01 says "<0.01", not "+0.00". The tab with no great beast counts
its wait from the level or the last beast, since "in 6 to 18 hours" was wrong once part of it had
passed. A button of an upgrade that is off no longer says "Click to stop when...", which was older.

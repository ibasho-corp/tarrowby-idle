---
id: "0654"
title: No corpses pile up between fights
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0654 — No corpses pile up between fights

## Context

A player saw the corpses in the pantry grow and thought that nothing was butchered between
fights, live or away. It was, at one attempt after each kill, and alike live and away. But a
miss keeps its corpse, and no attempt was ever left for it: in his save 10 corpses became 81
in a night of rats and 101 lay there after 893 kills. Nothing on the Combat page counted what
was cut, and the away report had it only among all other goods.

## Nick input

None: a defect of what was decided before.

## Scope

**In:** a second attempt after a kill while a corpse waits; the count on the Combat page; the lines in
the away report; a check over all that the character does by itself between other work.

**Out (do not do):** butchering while the character does other work than fighting.

## Acceptance criteria

- [x] A heap of corpses goes down as the character fights on, live and away alike.
- [x] The Combat page says what was butchered in this fight and what waits.
- [x] The away report says what was butchered, what waits and what came of it.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/hunt.rs`: a heap of 60 goes down within the hour.
- `crates/game/tests/by_itself.rs`: butchering, repair, dressings, arrows, food, fires, veins and
  troughs, each a night live, away and in two parts, and what the report says.

## Completion notes

Two nights of eight hours on barn rats, from the player's save at 16 and at 893 kills:

| From | | Kills an hour | Butchering | Corpses lying |
| --- | --- | --- | --- | --- |
| 16 kills | before | 90, 99 | 2.67 to 36.89 | 10 to 41 |
| | after | 89, 98 | 2.67 to 37.01 | 10 to 3 |
| 893 kills | before | 170, 176 | 31.69 to 46.48 | 101 to 27 |
| | after | 170, 177 | 31.69 to 46.55 | 101 to 4 |

What lies there at the end is what was missed last and the rare corpses, which the
character leaves to the player. With one attempt after a kill the heap went down only in
rests: a night with none left 81 of 10, one with some fewer.

The check over what the character does by itself found nothing else at fault: each works
away as it does live, and the report had a word of it already. It counts a time away
against one watched with the report itself as the listener, so nothing can be told to one
and not to the other. In the report the attempts are those of the work alone now: a
fight's cuts have their own line.

---
id: "0334"
title: Dragons, hide and scale
type: content
milestone: M2 systems
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0333"]
nick_input: none
completed: 2026-12-24
---

# 0334 — Dragons, hide and scale

## Context

Great beasts turn up (0333). Dragons are the ones a fighter hopes for: what they leave
makes armor nothing else does (`docs/design/combat.md` §10).

## Nick input

None asked. Default he may change: a set of scale takes about three grown dragons, some
three weeks once all three may come.

## Scope

**In:** three whelps and three grown dragons, their loot and trophies; six pieces of
dragonhide, six of dragonscale and their sets; docs and the GDD.

**Out (do not do):** blood and the wishbone (0395).

## Acceptance criteria

- [x] A fighter of its level in good armor beats every great beast, fed within two
  hours, unfed within five.
- [x] Hide and scale are never lost to a miss; a set takes what the table says and
  slows nothing.
- [x] Scale gives 10 to 25% more kills an hour than sky steel plate at 90.
- [x] No name is on the deny list.
- [x] All gates in the `run-gates` skill pass.

## Completion notes

- No rule was needed: dragons, hide and scale are rows of content, with two sets in the
  public tuning. `crates/game/tests/dragons.rs` holds the numbers.
- Grown dragons have more health than first planned (2,200, 2,500 and 4,000), so that one
  takes 45 to 50 minutes with good armor and food. Hide takes less off a blow than
  planned, or it would have been better than sky steel plate.
- The lining of scale is any leather, as plate's is. Thick leather opens at Leatherworking
  70, which would have closed scale to most smiths.
- A picture of 160 by 160 fills the fight's window at its own size, so a grown dragon is
  cut to its head, neck and forelegs by its file. Pictures and icons are stand-ins
  until the art is joined, each marked `STAND-IN` in the private files.
- GDD: part 03 updated.

### For the next playtest

- Whether three weeks to a set of scale feels like a goal or like a wait.
- Whether a dragon feels harder than the other great beasts.

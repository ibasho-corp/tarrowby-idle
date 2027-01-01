---
id: "0784"
title: "Trails: the rules of Tracking"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0765"]
nick_input: done
completed: 2026-12-31
---

# 0784 — Trails: the rules of Tracking

## Context

Tracking had a name, an icon and an empty page. It becomes gathering that ends, for certain, in a material that makes
a leather thing Rare (ticket 0765). This ticket has the rules and the content; the page comes next.

## Nick input

Decided: rare gear comes from Tracking too, by a prime animal and its part, and the skills Climbing and Mapmaking are
cut. The numbers are ours, to tune.

**Open:** whether the prime animal is fought. Until that is answered it is not: the trail ends with its hide.

## Scope

- An action's `trail: (signs, leaves)` (`crates/rules/src/trail.rs`). Each try that succeeds finds one sign; the last one
  ends the trail, gives one unit of `leaves`, and the trail begins again with no sign.
- `World::trails` has the signs found and the prime animals found, by trail. Leaving a trail keeps its signs. The save
  format's version is unchanged, and a trail that is gone from the content is kept aside.
- A trail uses nothing, so work that ends goes back to it. No treasure map sends the player to one. A lucky moment
  may make a small find Rare, as on a walk; the hide is Rare in any case.
  (Ticket 0788 turned that off: no lucky moment comes on a trail.)
- Eight trails, at Tracking 1 to 84, their small finds, and the prime hide (private files).
- Climbing and Mapmaking leave the skill list, with their two pets.

## Out of scope

The Tracking page, and with it any way to start a trail: until then the Wayfaring page stays out of the menu and the
bots follow no trail. The bank sheet, workbench, Almanac pages, sounds and notices. The balance of the economy.

## Acceptance criteria

- [x] A trail ends after exactly its signs and gives one hide; left, it keeps its signs; away gives what live play gives;
      work that ends goes back to it (`crates/rules/tests/trail.rs`).
- [x] A save in the middle of a trail goes on the same, and one from before the two skills were cut loads
      (`crates/game/tests/ladders.rs`).
- [x] On the hardest trail open a hide takes three to five hours (`crates/game/tests/trails.rs`).

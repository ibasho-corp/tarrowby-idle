---
id: "0625"
title: The homestead's yard, in which everything built stands
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0625 — The homestead's yard, in which everything built stands

## Context

Nick, after demo 17: "for homestead, I want when we build something, that it
shows up there, like in cookie clicker u add a grandma and can see her show up,
similarly if we build a fire we see it show up". A built station was a line in a
list and nothing else.

## Nick input

None. His note is the design; the details are in `docs/design/stations.md` §6.

## Scope

**In:** the yard at the head of the Homestead page; a picture for every grade of
every station, every project, every thing that helps at home, the plots, the pens,
the animals and the pets; outlines, scaffolds, fires, smoke, the drop into place;
the four seasons; the pointer and the click; the rest of the page laid out under it.

**Out:** the hour of the day. The game's look is dusk everywhere.

## Acceptance criteria

- [x] Whatever is built stands in the yard at once, and new things drop into place.
- [x] What can be built next is an outline; what is begun has a scaffold and rises.
- [x] A fire that is lit burns and smokes in the yard.
- [x] Pointing at a thing names it; a click picks its tray and brings it in sight.
- [x] A test goes over all content and fails for anything without a picture.
- [x] A test fails when a thing can't be pointed at in a full yard.
- [x] The page keeps to a budget of the GPU test.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `tests/it/yard.rs`, `skin::yard`, `skin::glyph::yard`, the page's row in
  `tests/it/gpu.rs`.

## Completion notes

- The class is "a thing built and nowhere seen". The shared place is
  `pages/yard.rs`: it asks the rules what stands and names it by its id, so new
  content needs a picture and no code.
- The pictures are drawn by the private repository's `docs/look/yard.py`; the
  file `skin/yard.ron` says where each stands, burns and smokes.
- `home::stand` (rules) tells the best thing of each spot, what holds things
  included; `home::best` leaves those out.
- Those that walk about are clicked only where nothing else is: the test that
  the pet covers nothing to click holds in the yard too.
- A click outside the list used to have no way to bring a tray in sight:
  `HomesteadUi::reveal`.

### For the next playtest

Open Homestead, then build something small, such as a pit kiln. Pick a fuel for
the campfire and cook. Look at the yard each time.

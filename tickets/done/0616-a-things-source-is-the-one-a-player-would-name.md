---
id: "0616"
title: A thing's source is the one a player would name
type: fix
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0616 — A thing's source is the one a player would name

## Context

Rock shards were said to come from Farming: the first page, by order, whose work can give a
thing was named, and working the soil turns up a shard now and then.

## Nick input

`None.` His notes on demo 17 say what he wants.

## Scope

**In:**
- `Content::givers`: what gives each item, and how many.
- The ranked `source` over it, the only one.

**Out (do not do):**
- What gives what in the content.

## Acceptance criteria

- [x] Work done for a thing comes before what turns it up by chance, at every level.
- [x] Every item of the content has a source, but for named ones nothing asks for.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/links.rs`: `sources_are_what_a_player_would_name`, which prints the whole table.
- Unit: `content::givers`.

## Completion notes

- With the old rule the check fails for 16 items at 37 levels; with the new for none.
- The table of every item was read whole, at levels 1, 40 and 100. Wrong beside rock shards: eggs, wool and
  others from patients of Healing (a present for a cure), sand from Prospecting, vegetables from a walk before the field, an alpha's
  ear from nowhere, great beasts' and camps' goods with no page of their own.
- The whetstone is given by nothing and asked for by nothing: an old thing some saves have.
- Found by the review: a new game was sent to Farming, with its padlock, for "any berry", though the hedgerow
  gives some: a crop counted as open while its ground was not. Reeds were said to come from Fishing at an island no
  boat reached yet. Tests: `a_source_is_a_page_that_is_open_wherever_one_is`,
  `what_needs_a_station_first_is_named_after_what_needs_a_level`, `a_crop_that_waits_is_the_farms`.

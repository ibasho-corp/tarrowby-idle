---
id: "0211"
title: "Bug: no tool can be assembled, a tool head is never found as an input"
type: bug
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-21
---

# 0211 — Bug: no tool can be assembled, a tool head is never found as an input

## Context

Found by the pacing bots (ticket 0602). `assemble_hatchet`,
`assemble_pickaxe`, `assemble_hammer` and `assemble_carving_knife` take a
head, which doesn't stack (it is improved on its own), so it is an
instance in the bank. `work::plan::take_inputs` looks for an input with
`Bank::pick_item` and `pick_tag`, which read stacks only: the action
always says an input is missing.

**Steps:** a new game; smith a hammer head; carve a shaft; open *Assemble
hammer*. **Expected:** it starts. **Actual:** `NoInputs(hammer_head)`.

So the starting tools are the only ones there will ever be. The bots'
hatchet breaks after about 8 hours of felling and their pickaxe after
about 9 of mining, and then nothing can be gathered.

## Nick input

None.

## Scope

**In:**
- An action's input may be an instance: which one is taken (the best
  effective quality? the player's pick?) follows `pick_item`'s rule for
  stacks, the highest quality first; never one that is locked, worn or
  worked on.
- The plan's `takes`, the completion, the failure's share and the `Used`
  event for an instance; the cards read the same plan.

**Out (do not do):**
- Making heads stack (they are improved one by one).
- Tuning any number (0603). (The trader's way out of a broken tool was
  added to this ticket while it was worked.)

## Implementation steps

1. A failing test on a content with a head that doesn't stack.
2. `state/bank.rs`, `work/plan.rs`, `work/mod.rs`; the conservation
   property covers instances used.
3. Run `cargo run --release -p wurmvor-idle --example balance`: the chain
   player makes a tool.

Estimated size: about 350 changed lines.

## Acceptance criteria

- [x] The failing test passes: a head and a shaft make a hammer, and both are gone.
- [x] A locked, worn or worked-on instance is never consumed.
- [x] The balance report's `made_tool` is no longer `never` for the chain and casual players.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: the plan and a completion with an instance input.
- Property: conservation with instance inputs.

## Completion notes

The cause was as reported: with a head in the bank, a start answered
`NoInputs(head)` (`crates/rules/tests/parts.rs`, written first and seen
failing).

- An input that doesn't stack takes the instances of the highest
  effective quality (damage counts), then the oldest; never one that is
  locked, worn, worked on or the tool in hand. A tag input may take either
  a stack or instances, whichever is better.
- `Plan.takes` says the item and its source (`Source::Stack` or
  `Source::Instances`); the recipe page shows the chosen head's quality
  and counts the heads held.
- `Event::Used` names an instance by its item and rarity, so the away
  report and the saves keep their shape: no migration.
- The property tests (conservation, away equals live, split, save,
  refusal...) play on a content whose saw is made of a blade that doesn't
  stack.
- The way out (`shops.ron`): **with no tool, no weapon and no coins
  nothing earns**, not even a fight, so any price above nothing is out of
  reach; and a free normal hatchet would be bought and sold for ever. So
  two new items, a crude hatchet and a crude pickaxe, QL 5, cost nothing
  and sell for nothing. The trader also sells a hammer and a carving
  knife, since making either needs one already. From nothing at all to a
  hammer of one's own takes six to seven hours of work (12 seeds,
  `crates/game/tests/it/recovery.rs`).

Bots, 20 seeds, 7 days, p50, before and after: `made_tool` for the chain
player never, now 6m04s; the casual never, now 13h10m; blacksmithing never,
now 12h03m; carpentry 1d00h; smithing 1d03h. The two gatherers make none and
live on crude tools. `stuck` was marked for every persona, now for none.

Not done: a head's rarity carrying to its tool (`keeps_rarity_of`) comes
with rarity (T40), which makes the first rare items.

GDD: no system change.

### For the next playtest

The agent's starting rules, for Nick to keep or veto:

- The trader gives away a crude hatchet and a crude pickaxe (QL 5, worth
  nothing), and sells a QL 10 hammer for 1c 20i and a carving knife for 1c.
  `docs/design/economy.md` proposes QL 20 starter tools for sale; 0603
  asks.
- A tool's quality comes from the plain average of its head and its shaft
  (`docs/design/quality.md` §3), one part each: a poor shaft pulls a good
  head down as much as the head lifts it.
- The best head goes first. Lock one to keep it.

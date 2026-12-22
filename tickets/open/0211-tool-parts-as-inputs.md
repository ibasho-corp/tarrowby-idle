---
id: "0211"
title: "Bug: no tool can be assembled, a tool head is never found as an input"
type: bug
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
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
- The trader's stock and any number (0603).

## Implementation steps

1. A failing test on a content with a head that doesn't stack.
2. `state/bank.rs`, `work/plan.rs`, `work/mod.rs`; the conservation
   property covers instances used.
3. Run `cargo run --release -p wurmvor-idle --example balance`: the chain
   player makes a tool.

Estimated size: about 350 changed lines.

## Acceptance criteria

- [ ] The failing test passes: a head and a shaft make a hammer, and both are gone.
- [ ] A locked, worn or worked-on instance is never consumed.
- [ ] The balance report's `made_tool` is no longer `never` for the chain and casual players.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: the plan and a completion with an instance input.
- Property: conservation with instance inputs.

## Completion notes

*(Filled in by the session that completes the ticket.)*

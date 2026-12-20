---
id: "0001"
title: Design proposals, ADRs and the M1 backlog
type: design-decision
milestone: M0 Setup
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0100"]
nick_input: decision
completed: 2026-12-19
---

# 0001 — Design proposals, ADRs and the M1 backlog

## Context

Nick's brief (2026-12-19): an incremental / idle game with all of the
sandbox crafting MMO's skills (researched from Wurmpedia and player
sheets, ADR-0002), run on Shuyi Engine, with heavy Melvor Idle UI
inspiration without copying it. The bootstrap (0100) set up the process;
this ticket brings the agent's research and design into the repository
as proposals for Nick, the technical architecture with its ADRs, and the
backlog for the first milestone.

## Nick input

**Decision**, as separate tickets: the eight design questions the
architecture needs defaults for are filed as 0002–0009, each with options
from real games and the agent's default. Work proceeds on the defaults.
Everything in `docs/design/` is marked "Proposed by the agent; Nick to
confirm".

## Scope

**In:**
- `docs/architecture.md`, `docs/plan/build-plan.md` (M1 ids replaced by
  ticket numbers, M2/M3 keep plan ids), `docs/design/roster.md` and the
  design proposals in `docs/design/`.
- ADR-0003 to ADR-0010 and the index.
- `docs/ROADMAP.md`: M1 (ticket list), M2, M3 (plan ids), engine
  proposals awaiting Nick's OK.
- Tickets 0002–0009 (design questions) and the M1 tickets 0201–0208,
  0301, 0401–0407, 0601.
- The first GDD draft in the private repository (its own pull request).

**Out (do not do):**
- Any code; filing M2/M3 tickets; filing engine tickets (each needs
  Nick's OK, `engine-change`).

## Implementation steps

1. Number the tickets per `tickets/README.md`'s blocks.
2. Write the tickets from `tickets/TEMPLATE.md` and the build plan.
3. Copy the docs; write the ADRs; update the indexes and the roadmap.
4. Open the private repository's GDD pull request.

Estimated size: about 5,000 changed lines (documents only).

## Acceptance criteria

- [x] Every M1 plan id has a ticket file with scope, steps, criteria, tests, size, blockers and a model pair.
- [x] D01–D08 are tickets 0002–0009, ask-nick style, each with a default.
- [x] Docs, ADRs, roadmap in place; design files say they are proposals.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11): the first draft, as a private pull request.
- [x] All gates in the `run-gates` skill that apply to documents pass.

## Tests required

- None (documents). Gates: `cargo fmt --all --check`, `typos`.

## Completion notes

**What was done**

- Ticket numbers (plan id → ticket): D01–D08 → 0002–0009; rules T01,
  T02, T04, T06, T07, T08, T09, T15 → 0201–0208 (the content schema, T04,
  lives in the rules crate, so 02xx); content T05 → 0301; screens T03,
  T10–T14, T16 → 0401–0407; T17 (bots, bench, scenarios) → 0601.
- The build plan's own block column used an older numbering (03xx
  gathering, 06xx UI, 09xx release...); every row now uses
  `tickets/README.md`'s blocks, including the M2/M3 rows, so they file
  into the right block later.
- `blocked_by` follows the plan's dependencies, plus 0301 → 0401 (0301
  appends to the glyph file 0401 creates) and 0201 → 0100.
- `docs/design/` holds the agent's proposals (pillars, skills, quality,
  actions and time, economy, combat, food and cooking, spirit, UI,
  progression, naming, open questions, roster); the README's table names
  the decision tickets.

**Deviations**

- The PR is over the ~3,000-line guide: it is documents only (the
  architecture alone is ~1,650 lines), copied from reviewed research, and
  splitting it would leave tickets pointing at docs not yet merged.
- The architecture and design files name the agent's research notes
  (engine proposals P1–P22, art and UX notes) that are not in this
  repository; the text says so.

**Notes for Nick**

- 0008 (art family) is time-sensitive: the recommended bundle's sale
  ends 2026-12-21 02:59 UTC.
- The engine proposals (P1–P22) are listed in `docs/ROADMAP.md` and are
  not filed; each waits for your OK.

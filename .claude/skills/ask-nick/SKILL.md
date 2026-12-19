---
name: ask-nick
description: Use when working a 00xx design-decision ticket, or whenever a game-system question (which skills, levels and XP, items and recipes, combat, offline progress, the look and feel, the title) comes up. Covers running the decision with Nick (the owner) and recording it in docs/design/. Not for technical questions, which the agent decides (write-adr).
metadata:
  version: "1.0"
---

# Ask Nick a game-design question

Nick decides **game design**. The agent decides **everything technical** and never
asks Nick about languages, libraries, architecture or code. Nick likes being
asked design questions *with examples from real games* and the option to
describe his own vision.

## Format for each question

Ask at most **3 questions per message**. For each:

```
### <Question in plain words>

**A. <Name> — like <Game>**
How it works in <Game>: <1–2 sentences, concrete>.
How it would feel here: <1 sentence>.

**B. …** (2–4 options total, genuinely different from each other)

**My recommendation:** <letter> — <one-sentence reason tied to what Nick
already said he wants (an idle game with the source MMO's skills and depth,
a UI inspired by Melvor Idle)>.

**Or describe your own.** Mixing options is fine ("A but with B's …").
```

Rules:

- Use games Nick will likely know: Melvor Idle and Melvor Idle 2, the MMO
  the skills come from, RuneScape and Old School RuneScape, Idle Clans,
  IdleOn, NGU Idle, Kittens Game, Cookie Clicker, Antimatter Dimensions,
  Stardew Valley, Factorio, Valheim.
- Melvor Idle is a UX reference only (AGENTS.md rule 15): an option may be
  "a sidebar of skills, like Melvor", never "Melvor's exact layout,
  colors or names".
- An option drawn from the MMO's facts uses generic words; its invented
  names are renamed (AGENTS.md rule 14).
- Show numbers when it helps (a sample XP curve: level 10 in 20 minutes,
  level 50 in 3 days of idle time; an offline cap of 12 hours) and
  pictures for anything visual: a `cargo shuyi frame-png` of a prototype,
  or a mockup (ticket 0110 writes the mockup skill). Pictures go in the
  private repository (`docs/pictures/`), never this one.
- Keep each option honest about downsides.
- If the question has sub-questions that only matter for some answers, ask
  them *after* the main answer, not all at once.
- Before asking, check each option against the data and the rest of the
  design: don't offer an option that can't work as written. When an
  answer conflicts with something, say so and ask right away, before
  implementing any of it.
- If Nick answers vaguely ("whatever feels like Melvor"), take the
  recommended option, state exactly what you're recording, and let him veto.

## Recording the answer

1. Write `docs/design/<topic>.md` (topic named in the ticket) with:
   - `Decided: YYYY-MM-DD` and `Source: ticket NNNN`
   - **Nick's words**, quoted verbatim.
   - **The rule set** derived from it, concrete enough to implement:
     formulas, numbers, lists, edge cases. Mark numbers you chose as
     starting values ("tunable") vs things Nick fixed.
   - **Open sub-questions** deferred to later, if any.
2. Update the table in `docs/design/README.md`.
3. When the answer adds, removes or reshapes a system (not when it only
   sets a value, a layout or a color), update the game design document's
   part for that system (`private/docs/gdd/`, AGENTS.md rule 11): write
   the answer as the game's rule there, not as Nick's quote, and land it
   with the `content-change` skill.
4. If the answer changes what downstream tickets must do, edit those
   tickets' steps and acceptance criteria in the same PR (they're still in
   `open/`).
5. Archive the decision ticket as in the `work-ticket` skill.

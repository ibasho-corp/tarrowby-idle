# Game design

Status: Proposed by the agent, 2026-12-19; Nick to confirm

Nick decides how the game plays. Each file here describes one area of the
game as a concrete set of rules, with numbers. Implementation tickets treat
these files as the source of truth and never invent design that isn't here.

**What Nick has decided is marked so, with its ticket; the rest is an agent
proposal until he confirms it.**
Each file carries the line "Proposed by the agent, 2026-12-19; Nick to
confirm". When Nick answers a question (through a `00xx` ticket and the
`ask-nick` skill), the file gets `Decided: <date>`, `Source: ticket NNNN` and
a *Nick's words* section with his answer quoted, and the row below changes to
"decided".

The game's title, "Tarrowby Idle", is held in one variable (see
[`naming.md`](naming.md)). These files say "the game" or `{game}`.

How to read the numbers:

- A plain number is the proposed starting value.
- **[tune]** marks a number the balance bots will move to hit the targets
  given in the same file. Nick confirms the *target*, not the knob.
- **[verify]** marks a remembered Wurm Online fact that someone should check
  on Wurmpedia before we lean on it.
- **D01-D08** are the design questions filed as tickets 0002-0009 (each
  with the agent's default; work proceeds on the default until Nick
  answers). All questions are collected in [`open-questions.md`](open-questions.md).

What the game is, in Nick's words (2026-12-19), until `00xx` tickets turn
it into rules: an incremental / idle game with the skills and depth of a
sandbox crafting MMO (the facts researched from Wurmpedia, ADR-0002), with
a UI that takes heavy inspiration from Melvor Idle without copying it.

## What covers what

| Topic | File | Ticket | Status |
| ----- | ---- | ------ | ------ |
| The 4 pillars every other choice is checked against | [`pillars.md`](pillars.md) | to file (00xx) | Proposed, Nick to confirm |
| The skill roster: every skill id, the 30 pages in 8 groups, the phases | [`roster.md`](roster.md) | 0301, 0222 | Cuts, merges and three new skills **decided** 2026-12-22 (0222); the rest proposed |
| Skills: the 0-100 decimal model, how fast they rise, unlocks, parents and children, tool skills, the 7 characteristics, all 31 skill pages | [`skills.md`](skills.md) | 0222 + to file (00xx) | §5.1 and §5.2 **decided** 2026-12-22 (0222); the rest proposed |
| Quality (QL): materials, averaged stacks, upgrading, wear, rarity | [`quality.md`](quality.md) | 0220, 0231 (upgrading and wear) + to file | Proposed, Nick to confirm; §5 and §6 **decided** 2026-12-22 |
| Stations: their grades, fires and fuel, kilns and charcoal piles | [`stations.md`](stations.md) | 0335 to 0339 | Proposed, Nick to confirm |
| Actions and time: timers, success chance, Familiarity, work orders, offline time, the away summary, Rested | [`actions-and-time.md`](actions-and-time.md) | 0002 (D01), 0212, 0224 + to file | No stamina or hunger **decided** 2026-12-21 (0212); Rested's +50% for up to 8 hours **decided** 2026-12-22 (0224); the rest proposed |
| Economy: bank, coins, the Trader, contracts, sale value by QL | [`economy.md`](economy.md) | 0214, 0217, 0224 + to file (00xx) | Three coins (0224), the pantry (0217) and the free crude tools (0214) **decided** 2026-12-22; the rest proposed |
| Combat: idle auto-combat, fight modes, focus, stances, wounds, areas, creatures, loot, death | [`combat.md`](combat.md) | 0005 (D04), 0219 + to file | The sword and shield a new player starts with **decided** 2026-12-22 (0219); the rest proposed |
| Food and cooking (only ever a bonus): Nourishment, the four food values, meals, Talents, recipe discovery | [`food-and-cooking.md`](food-and-cooking.md) | 0212, 0215 + to file (00xx) | Food only adds, the four food values (0212) and finding recipes (0215) **decided**; the numbers proposed |
| The smiths' trades: metals, weapons, armour in slots, jewelry, locks and strongboxes | [`smithing.md`](smithing.md) | 0320 to 0324 | Proposed, Nick to confirm |
| Wood: twelve woods, the grove, furniture, projects and boats, bows and hunting | [`wood.md`](wood.md) | 0325, 0326, 0328, 0329 | Built with the agent's defaults 2026-12-23; Nick to confirm |
| Farming: fields, the garden, seed, soil, seasons, crop rotation, the rounds | [`farming.md`](farming.md) | 0350, 0351, 0352 | Built with the agent's defaults 2026-12-23; seasons and rotation asked for by Nick 2026-12-24; Nick to confirm |
| The ranch: pens, breeding, the rounds, taming, a beast beside you | [`ranch.md`](ranch.md) | 0355, 0356 | Built with the agent's defaults 2026-12-23; Nick to confirm |
| Pets: one animal a skill, when it comes, what it gives, the Collection page | [`pets.md`](pets.md) | 0235, 0416 | The pace **decided** 2026-12-22 (0235); the rest proposed |
| Spirit: four deities, faith, favor, priesthood, enchants, meditation paths | [`spirit.md`](spirit.md) | 0004 (D03) + to file | Proposed, Nick to confirm |
| The screen: the shell, each page, the look (earthy sidebar, parchment panels), how it differs from Melvor | [`ui.md`](ui.md) | 0003 (D02), 0008 (D07), 0010 + to file | Proposed, Nick to confirm; §5 Controls (mouse only) **decided** 2026-12-20 (0010) |
| The look: materials, palette, letters, light, motion, the kit | [`look.md`](look.md) | 0504 | Proposed, Nick to confirm |
| The sound: its music by page, its effects, the volumes | [`sound.md`](sound.md) | 0510 | Proposed, Nick to confirm |
| Progression: the first 10 minutes, first hour, first week, the long arc, the vertical slice | [`progression.md`](progression.md) | 0006 (D05), 0009 (D08) + to file | Proposed, Nick to confirm |
| The slice: what a player can do in the first demo | [`slice.md`](slice.md) | 0601 | Proposed, Nick to confirm |
| Names: the title variable, the rename table (Wurm nouns to our own), our system names | [`naming.md`](naming.md) | 0007 (D06) + to file | Proposed, Nick to confirm; §1 The title **decided** 2026-12-21 (0007) |
| Questions for Nick, each with options from real games and the agent's default | [`open-questions.md`](open-questions.md) | 0002-0009 (D01-D08) + new | Waiting on Nick |

The readable game design document (GDD) that sums all of this up lives in
the private repository (`private/docs/gdd/`), because it names real Wurm
Online sources and the art plan. It summarizes and never decides: this
folder stays the source of truth (AGENTS.md rule 3). It is rewritten as
decisions land.

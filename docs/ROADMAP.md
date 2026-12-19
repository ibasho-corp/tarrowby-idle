# Roadmap

The milestones the game is built in. Tickets name one in their `milestone`
line; the ticket blocks (`tickets/README.md`) say what kind of work a
ticket is, not when. A milestone closes when it has no open ticket left.

| Milestone | Goal | Done when |
| --------- | ---- | --------- |
| **M0 Setup** | The repository works like Visions of Shuyi's (ADR-0001): CI, security, tickets, skills, the first design decisions asked | The bootstrap (0100) and its `01xx` follow-ups that M1 needs are done; the first `00xx` decisions are answered |
| **M1 Vertical slice** | One gathering skill and one production skill, end to end: the idle tick, XP and levels, the bank, offline progress, a save, the shell UI with real art | A player can train both skills for an hour, close the game, come back and see what was earned; Nick plays it on the itch playtest page |
| **M2 All skills** | Every skill of the design, at a first depth: gathering, production, combat and creatures, with their items and recipes as data | Every skill in `docs/design/` has a page, actions, items and a balance bot run |
| **M3 Depth** | The long game: quality and materials, upgrades, unlocks, mastery-like goals, events, the systems that keep an idle game going for months | The design's late-game systems are in, and the long-run bot plays a month of game time without a stall |
| **M4 Release** | A game to sell: the final title (it is a placeholder until then), store pages, Steam and itch, polish | `cargo shuyi verify --complete` passes; Nick signs off on the release build |

## Now

- M0: 0100 (done) set the process up. Next: the `01xx` follow-ups
  (0101–0113), the first `00xx` design decisions (which skills, the core
  loop, the shell's layout), and the first art purchase (`05xx`).

## Requests to Shuyi Engine

Engine features this game needs and the engine lacks, each an engine
ticket filed with Nick's OK (the `engine-change` skill). One line each:
the engine ticket (`engine#NNNN`), what it gives, and the game tickets
waiting on it.

*(none yet)*

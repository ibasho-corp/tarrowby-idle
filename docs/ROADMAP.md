# Roadmap

The milestones the game is built in. Tickets name one in their `milestone`
line; the ticket blocks (`tickets/README.md`) say what kind of work a
ticket is, not when. A milestone closes when it has no open ticket left.

| Milestone | Goal | Done when |
| --------- | ---- | --------- |
| **M0 Setup** | The repository works like Visions of Shuyi's (ADR-0001): CI, security, tickets, skills, the first design decisions asked | The bootstrap (0100) and its `01xx` follow-ups that M1 needs are done; the first `00xx` decisions are answered |
| **M1 Vertical slice** | Title → shell with a sidebar → Woodcutting, Mining, Carpentry and Smithing (smelt and blacksmithing) with QL, tools with QL and wear → bank and shop → save, load and offline progress with the away card → one combat area (4 creatures) → Character, Arms and Tools sheets. Glyph skin, public stand-in content | A player can train the slice's skills for an hour, close the game, come back and see what was earned; the slice's `play.ron` scenarios, bots and bench pass (0601); Nick plays it on the itch playtest page |
| **M2 All skills** | Every skill of the design at a first depth: the systems every remaining skill needs (modifiers, improve and repair, projects and stations, farm, ranch, faith and meditation, gear and combat v2, body and food, the import tool), then a content pack per sidebar page, then a breadth closure | Every skill in [`design/roster.md`](design/roster.md) has an action (or is a tool or passive skill one uses), every page opens, and a balance bot run reports its pacing (T39) |
| **M3 Depth** | The long game: rarity sparks, Rested and meal knacks, work orders, tooltips with breakdowns, kitchen discovery, breeding, favor and enchanting, combat v3, the picture skin and the first art drop, the Almanac and Log, bots II and balance, performance on full content, audio | The design's late-game systems are in, and the long-run bot plays a month of game time without a stall |
| **M4 Release** | A game to sell: the final title (it is a placeholder until then), store pages, Steam and itch, polish | `cargo shuyi verify --complete` passes; Nick signs off on the release build |

## Now

- M0: 0100 (done) set the process up; the `01xx` follow-ups (0101–0113)
  are open. 0001 filed the design proposals ([`design/`](design/README.md)),
  the architecture ([`architecture.md`](architecture.md)), ADR-0003 to
  ADR-0010, the build plan ([`plan/build-plan.md`](plan/build-plan.md))
  and the M1 backlog below.
- Design questions for Nick, each with the agent's default (work proceeds
  on the defaults): 0002 offline cap and Rested, 0003 screen size, 0004
  priests and improving, 0005 the cost of death, 0006 one character or a
  household, 0007 app id and a title shortlist, 0008 the art family
  (**the recommended bundle's sale ends 2026-12-21 02:59 UTC**), 0009 the
  novice curve. More questions wait in
  [`design/open-questions.md`](design/open-questions.md).

## M1 tickets

In wave order ([`plan/build-plan.md`](plan/build-plan.md) §2). Critical
path: 0201 → 0202 → 0203 → 0204 → {0206, 0207} → 0402 → 0403 → 0404 →
0601 (0205 before 0403; 0208 → 0407 beside the UI lane).

| Wave | Tickets |
| ---- | ------- |
| 1 | 0201 rules crate skeleton and fence · 0401 game UI foundation |
| 2 | 0202 units, decimal text, curves and luck (0401 continues) |
| 3 | 0203 content schema, loader and validation |
| 4 | 0301 roster tree and slice stand-ins · 0204 world, Sim, the time loop and the bank |
| 5 | 0205 the action engine and Plan · 0206 away time and catch-up · 0207 saves |
| 6 | 0402 session, wall clock, storage and the title · 0208 combat v1 |
| 7 | 0403 the shell frame |
| 8 | 0404 Cards and Workbench · 0405 toasts, modals and the away card · 0406 bank and shop · 0407 combat page, sheets, Character, Settings |
| 9 | 0601 slice closure: scenarios, bots, bench |

## M2 and M3 (plan ids, filed when their milestone starts)

- **M2 systems:** T18 modifiers · T19 improve and repair · T20 projects,
  stations, Homestead · T21 farm plots · T22 ranch v1 · T23 faith and
  meditation tracks · T24 gear and combat v2 · T25 body and food · T26
  import tool and the deny list.
- **M2 content packs** (each a private PR plus a public parity and pin
  PR): T27 gathering · T28 wayfaring and archaeology · T29 refining · T30
  carpentry and bowcraft · T31 smithing I · T32 smithing II · T33
  tailoring and apothecary · T34 cooking and butchery · T35 farming and
  ranch · T36 arms and the bestiary · T37 archery, thievery, siege,
  pastimes · T38 the faith pack.
- **M2 closure:** T39.
- **M3:** T40 rarity sparks · T41 Rested, buffs and knacks · T42 work
  orders · T43 tooltips and bank keyboard · T44 kitchen discovery · T45
  breeding · T46 favor and enchanting · T47 combat v3 · T48 picture skin
  and the first art drop · T49 Almanac, Log, Settings · T50 bots II and
  balance · T51 performance on full content · T52 audio cues.

## Requests to Shuyi Engine

Engine features this game needs and the engine lacks, each an engine
ticket filed with Nick's OK (the `engine-change` skill). One line each:
the engine ticket (`engine#NNNN`), what it gives, and the game tickets
waiting on it.

*(none filed yet.)* Proposed by the agent, each waiting for Nick's OK
before an engine ticket is filed; the game uses the workaround named in
[`architecture.md`](architecture.md) §15 meanwhile and never waits:

- P1 wall time and missed time for a running game (removes `clock.rs`; 0402)
- P12 optional shortcuts and no-controller games (0401)
- P8 number and duration styles from the language pack (0401)
- P16 a ship bar for endless games (`verify --complete` in CI)
- P4 bounded history and time as an advance command (0402)
- P11 a page host inside a persistent frame (0403)
- P9 / P10 a button and pressable card; a slot grid (0404, 0406)
- P6 / P7 decimal text; keyed rows and references (0202, 0203)
- P3 keeping web saves (0402)
- P5 quantiles in playtests (0601)
- P2, P13–P15, P17–P22 and two new ones (several English files on the
  short path; a script step that passes time): see architecture §15.

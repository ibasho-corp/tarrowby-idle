# Roadmap

The milestones the game is built in. Tickets name one in their `milestone`
line; the ticket blocks (`tickets/README.md`) say what kind of work a
ticket is, not when. A milestone closes when it has no open ticket left.

| Milestone | Goal | Done when |
| --------- | ---- | --------- |
| **M0 Setup** | The repository works like Visions of Shuyi's (ADR-0001): CI, security, tickets, skills, the first design decisions asked | The bootstrap (0100) and its `01xx` follow-ups that M1 needs are done; the first `00xx` decisions are answered |
| **M1 Vertical slice** | Title → shell with a sidebar → Woodcutting, Mining, Carpentry and Smithing (smelt and blacksmithing) with QL, tools with QL and wear → bank and shop → save, load and offline progress with the away card → one combat area (4 creatures) → Character, Arms and Tools sheets. The glyph skin, and the picture skin with the first bought itch.io art (icons, UI frames, creatures); public stand-in content | A player can train the slice's skills for an hour, close the game, come back and see what was earned; the slice's `play.ron` scenarios, bots and bench pass (0601); Nick plays it on the itch playtest page |
| **M2 All skills** | Every skill of the design at a first depth: the systems every remaining skill needs (modifiers, upgrading, projects and stations, farm, ranch, faith and meditation, gear and combat v2, body and food, the import tool), then a content pack per sidebar page, then a breadth closure | Every skill in [`design/roster.md`](design/roster.md) has an action (or is a tool or passive skill one uses), every page opens, and a balance bot run reports its pacing (T39) |
| **M3 Depth** | The long game: rarity, Rested and meal talents, work orders, tooltips with breakdowns, kitchen discovery, breeding, favor and enchanting, combat v3, the Almanac and Log, bots II and balance, performance on full content, audio | The design's late-game systems are in, and the long-run bot plays a month of game time without a stall |
| **M4 Release** | A game to sell: store pages, Steam and itch, polish | `cargo shuyi verify --complete` passes; Nick signs off on the release build |

## Now

- M1: the demo is built: every ticket of the table below, and past it the
  look (0504 to 0509), the sound (0510, 0514, 0517), cooking and finding
  recipes, Rested and the bed, the pantry, three coins, our own skills and
  numbers, and upgrading. What is left: 0106, 0107, 0108, 0110, 0603,
  0604.
- M0: 0101 to 0105, 0109 and 0111 are open.
- Decided by Nick: 0007 the title, 0008 the art family, 0010 mouse only
  ([ADR-0011](adr/0011-mouse-only-no-keyboard-shortcuts.md)), 0212 no stamina
  or hunger, 0222 the skills, 0224 three coins and Rested's bonus, 0231
  nothing breaks, 0390 to 0393 eight skills joined into others, 0394
  American English.
- Still to ask, each with the agent's default (work proceeds on the
  defaults): 0002 the cap on time away and whether Rested needs a bed, 0003
  the screen's size, 0004 priests and upgrading, 0005 the cost of death, 0006
  one character or a household, 0009 the novice curve. More questions wait in
  [`design/open-questions.md`](design/open-questions.md).

## M1 tickets

In wave order ([`plan/build-plan.md`](plan/build-plan.md) §2). Critical
path: 0201 → 0202 → 0203 → 0204 → {0206, 0207} → 0402 → 0403 → 0404 →
0601 (0205 before 0403; 0208 → 0407 beside the UI lane).

| Wave | Tickets |
| ---- | ------- |
| 1 | 0201 rules crate skeleton and fence · 0401 game UI foundation |
| 2 | 0202 units, decimal text, curves and luck · 0501 the picture skin (0401 continues) |
| 3 | 0203 content schema, loader and validation |
| 4 | 0301 roster tree and slice stand-ins · 0204 world, Sim, the time loop and the bank |
| 5 | 0205 the action engine and Plan · 0206 away time and catch-up · 0207 saves |
| 6 | 0402 session, wall clock, storage and the title · 0208 combat v1 |
| 7 | 0403 the shell frame |
| 8 | 0404 Cards and Workbench · 0405 toasts, modals and the away card · 0406 bank and shop · 0407 combat page, sheets, Character, Settings |
| 9 (done) | 0408 remove keyboard shortcuts and key paths (mouse only, 0010) · then 0601 slice closure: scenarios, bots, bench |
| any, after 0501 and 0008 | 0502 the first art drop (done) |

## Skills of our own (Nick, 2026-12-22, ticket 0222)

Built in this order, after upgrading (0220), more smithing
(T31) and more combat areas (T36):

1. 0227 Roadbuilding: lay roads to the places you work, a bonus at each. (Done.)
2. 0228 Ghost Hunting: haunted places, fought with what you make.
3. 0229 Storytelling: tales found while playing, told to a crowd.

Until one is built its page is hidden.

## Before 1.0 (M4)

- 0717: in the version right before the release, ask Nick whether Fighting gets a tree of
  passive bonuses bought with coins, and each weapon skill a tree of its own, and whether
  that goes in 1.0 or after.

## After 1.0

- Locksmithing: after 1.0.

## M2 and M3 (plan ids, filed when their milestone starts)

- **M2 systems:** T18 modifiers · T19 upgrading (0220, 0221, 0231) · T20 projects,
  stations, Homestead · T21 farm plots (0350, 0351: done) · T22 ranch v1 (0355, 0356: done) · T23 faith and
  meditation tracks · T24 gear and combat v2 · T25 body and food (0305,
  0307, done) · T26 import tool and the deny list.
- **M2 content packs** (each a private PR plus a public parity and pin
  PR): T27 gathering (foraging, digging and fishing: 0304, done) · T28 wayfaring and archaeology · T29 refining · T30
  carpentry and bowcraft · T31 smithing I · T32 smithing II · T33
  tailoring and apothecary · T34 cooking (0305, 0307, 0308, done) and butchery · T35 farming (0350, done) and the
  ranch (0355, done) · T36 arms and the bestiary · T37 archery, thievery · T38 the
  faith pack.
- **M2 closure:** T39.
- **M3:** T40 rarity (0232, 0233, 0234, 0414, 0415: done) · T41 Rested (0306, done), buffs and talents · T42 work
  orders · T43 tooltips and breakdowns · T44 kitchen discovery (0215, 0413, done) · T45
  breeding · T46 favor and enchanting · T47 combat v3 · T49 Almanac, Log,
  Settings · T50 bots II and
  balance · T51 performance on full content · T52 audio cues (0510,
  0517, done).

## Requests to Shuyi Engine

Engine features this game needs and the engine lacks, each an engine
ticket filed with Nick's OK (the `engine-change` skill). One line each:
the engine ticket (`engine#NNNN`), what it gives, and the game tickets
waiting on it.

Filed in the engine's pull request
[ibasho-corp/shuyi-engine#1074](https://github.com/ibasho-corp/shuyi-engine/pull/1074)
(Nick asked for them on 2026-12-19; merged 2026-12-20, so each is now a
ticket in the engine's backlog). The game uses the workaround named in [`architecture.md`](architecture.md) §15
meanwhile and never waits:

- engine#3386 wall time and missed time for a running game (P1; removes `clock.rs`; 0402)
- engine#4129 number and duration styles from the language pack (P8; 0401)
- engine#4051 a ship bar for endless games (P16; `verify --complete` in CI)
- engine#3613 bounded history and time as an advance command (P4; 0402)
- engine#4132 a page host inside a persistent frame (P11; 0403)
- engine#4130 / engine#4131 a button and pressable card; a slot grid (P9 / P10; 0404, 0406)
- engine#3847 / engine#3848 decimal text; keyed rows and references (P6 / P7; 0202, 0203)
- engine#3387 keeping web saves (P3; 0402)
- engine#3849 baking a game's own kinds (P17), engine#3850
  sheets into named pictures (P18; 0501 cuts grid sheets meanwhile),
  engine#3851 smaller sizes (P19), engine#3852
  spreadsheet tables (P21), engine#4053 art picks from bought packs (P22)
- Setup found while bootstrapping: engine#4056 the template's engine-changes
  dispatch, engine#4057 the template's supply-chain checks.
- engine#4626 a sprite joins an earlier batch of its texture and blend when
  nothing drawn between them overlaps it, so a grid of pictures and letters
  needs no passes ordered by hand (0738; filed in
  [ibasho-corp/shuyi-engine#1168](https://github.com/ibasho-corp/shuyi-engine/pull/1168);
  meanwhile the bank's trays are drawn in passes)
- engine#4647 on Windows a game in full screen never shows an old frame when
  an overlay opens over it (filed in
  [ibasho-corp/shuyi-engine#1235](https://github.com/ibasho-corp/shuyi-engine/pull/1235))
- Had since the pin of 2026-12-24 (ticket 0640): engine#2429, 2430, 2431, 3240, 3612,
  4050, 4052, 4054, 4055, 4133 and 4241.
- Still only proposed (architecture §15): several English files on the
  short path; a script step that passes time.
- Proposed for a mouse-only game (ticket 0010, ADR-0011; not filed, each
  needs Nick's OK). Engine tickets 2429, 2430, 4133 and 3230 don't cover
  them:
  - the engine's Options and Key bindings screens played by the pointer
    alone: a clickable way out (today only Cancel leaves them), and
    their yes/no questions (Restore defaults, keep the changes) and the
    volume box answered by a click (today by keys only); the game opens
    neither meanwhile (0407, 0408);
  - the ship bar's `settings` part passing for a game with no bindings of
    its own and no Key bindings screen (today `Ship::rebinding` is
    required, and engine#4051 refuses to waive `settings`);
  - a game played by the pointer alone: `check --target` asks for a
    pointer, not a keyboard (engine#2429 refuses targets with no
    keyboard for a no-controller game), and the six `UiAction`s may go
    unbound once every engine screen it shows is pointer-played;
  - a scroll bar to click and drag on a scroll panel or a `ListCursor`
    list (engine#3234 scrolls by the wheel and the focus only; its notes
    say scroll bars have no ticket); the game draws its own meanwhile.
- Already ticketed in the engine and wanted by the mouse-only game (no
  request needed): engine#3472 click and wheel steps in the script, for
  `play.ron` (0601 uses debug channels until then); engine#2430 the
  cursor stays shown and turns to a hand over a hit.

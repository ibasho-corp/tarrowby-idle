# AGENTS.md

How to work on Tarrowby Idle, for people and coding agents alike. Claude
Code reads it through `CLAUDE.md`. It is loaded into every step of every
agent, so it holds only the rules: how to do a task is in its skill.

**What the game is:** an incremental / idle game built from the skills,
materials and crafts of a sandbox crafting MMO, with a UI that takes heavy
inspiration from Melvor Idle without copying it. Rust, on
[Shuyi Engine](https://github.com/ibasho-corp/shuyi-engine); desktop and
web. The engine's book: `cargo shuyi docs <query>`.

## Shared instructions and skills

One set of rules for any model. A ticket's `model` line names its
Claude/OpenAI pair (`tickets/README.md`). The skills live in
`.claude/skills/`; Codex reads them through `.agents/skills/` loaders:
after an edit, or an engine skill update, run `pwsh -File
scripts/sync-agent-skills.ps1` (`-Check` verifies). A named tool in a
workflow describes an operation: use your harness's own, run the required
checks yourself where hooks don't, and never change another harness's
settings.

## Who decides what

- **Nick (owner)** decides *game design*: which skills, how they level,
  items and recipes, combat, progression, offline rules, monetization, the
  look and feel, the final title. He does **not** review code and does
  **not** want technical questions. Ask him design questions only via the
  `ask-nick` skill (options drawn from real games + "describe your own").
- **The coding agent** decides everything technical and records
  significant choices as ADRs in `docs/adr/`.
- **Nick merges every pull request**, in this repository and the engine's.
  An agent opens the PR, gets its checks green and tells him it is ready;
  it never runs `gh pr merge` or turns on auto-merge. Every engine step
  (an engine ticket, an engine PR, a change to an open engine ticket)
  waits for his OK first.

## Hard rules

1. **Work one ticket at a time** from `tickets/open/`, using the
   `work-ticket` skill. One ticket = one branch = one PR. The PR moves the
   ticket to `tickets/done/`. A ticket that needs an engine change follows
   the `engine-change` skill (an engine PR in `ibasho-corp/shuyi-engine`
   first, then the game's PR that moves the pin). The template's weekly
   `engine-changes` issue is worked as its own ticket (ticket 0104 writes
   its skill).
2. **No unticketed work.** Don't write game code "to get a head start".
   Found something else to do? Create a ticket (`write-ticket` skill).
3. **Never invent game-design answers.** They come from `docs/design/`
   (decided by `00xx` tickets) and the game design document in the private
   repository, `private/docs/gdd/` (`cargo shuyi private-assets` checks it
   out). If one is missing, the ticket is blocked; say so.
4. **Respect crate boundaries** (*The layers*, below): the rules crate is
   pure and deterministic (no I/O, no clock, no floats, no randomness but
   its seeded `SimRng`); state changes only through commands; only the
   engine's `shuyi-app` touches the window, files, clock and audio.
5. **Tests are the review.** Run the `run-gates` skill before pushing.
   Never weaken a gate to pass it.
6. **Licensing:** the game is proprietary (`LICENSE`) and will be sold.
   Only ship dependencies and assets under permissive licenses (`deny.toml`'s
   list for crates): no GPL/LGPL/MPL/copyleft, no non-commercial, nothing
   that costs money per copy. Bought art is allowed under its store
   license. Every non-crate asset gets a row in `THIRD_PARTY_ASSETS.md`.
   Never change `LICENSE`; that is Nick's call.
7. **Never hard-code a key.** Code reacts to actions; text names keys
   through the player's keymap (`shuyi-input`).
8. **Graphics are a skin.** A screen builds plain data (a view) and a skin
   paints it; the rules, the bots and saves know nothing about the look.
   Tests of what happened read the view or the state; only tests of a look
   read cells and colors.
9. **Code far bigger than the job is a signal.** Write how many lines a
   change should take before coding, measure it after, and at 3× or more
   run the `engine-friction` skill (engine feature, engine ergonomics,
   game-side structure, or accept). The engine never names a game
   concept, and the game never waits on the engine. Until ticket 0103's
   `code-lines` exists, measure with `git diff --numstat` on `*.rs`.
10. **A PR stays under about 5,000 changed lines, one topic each**: past
    that a session runs out of context. Plan a ticket at about 3,500 or
    fewer and split it with `write-ticket` *before* coding if it won't
    fit. A PR over about 3,000 gets a review by a separate agent before it
    opens. Generated and binary files (`linguist-generated` in
    `.gitattributes`) don't count.
    Until ticket 0102's `pr-size` exists, read `git diff --stat
    origin/main...HEAD`.
11. **Keep the game design document current.** The GDD,
    `private/docs/gdd/`, sums up the whole design in one readable
    document. A change that adds, removes or reshapes a game system (a
    skill, a mechanic, a mode, a screen family, a change of direction)
    edits the part that describes it in the same ticket, as a private pull
    request (the `content-change` skill). Tuning a number, a fix, a
    refactor, tooling and content inside a system (one more recipe) don't.
    The test: would the GDD's text now be wrong about how the game works?
    It summarizes and never decides: `docs/design/` stays the source of
    truth (rule 3).
12. **Report a harness problem; don't loop on it.** When the environment or
    tooling is broken (missing access, a tool, hook or MCP server that
    fails or hangs, an instruction that contradicts the code), work around
    it if that is safe, add it to a `Harness problems:` line in the PR body
    (what failed, the command, what you did instead; never a secret or a
    file's contents), and carry on with the work that doesn't depend on
    it. If it will recur, or an earlier PR's `Harness problems:` line
    already names it, file a ticket (`write-ticket`).
13. **Sourcing** (ADR-0002). Wurmpedia's (wurmpedia.com) content is owned
    by its contributors and licensed only to the owners of the MMO it
    documents, and player-made sheets belong to their authors. So the
    game's data is written as facts in our own words and our own numbers,
    never copied prose, tables, images or icons, with the source page
    named in a comment beside the data or in the research notes (in the
    private repository's `docs/`). Never fetch it faster than one page
    every several seconds, and never get around its bot protection.
14. **Names.** The game's title is "Tarrowby Idle" (Nick, 2026-12-21; just
    "Tarrowby" on the logo and the title screen's art), held in one place:
    `shuyi.ron`'s `app` name (with `web.title`, which the page's tab
    shows, and `app_info.rs`, which `cargo shuyi app-info` writes from it)
    and the `title.name` text key in `crates/game/files/en.ron`. Never
    write it anywhere else in code or player text: ask for the key. The
    app id and save folder (`com.ibasho.tarrowby`, `tarrowby`) are final:
    changing them loses players' saves. Tickets and notes from before
    2026-12-21 call the game by its old working title. The MMO's invented proper nouns (gods, kingdoms,
    servers, moon metals, unique creatures, spell names) are always
    renamed to originals; generic words (iron, carpentry, a wolf) stay.
    The word "Wurm" never appears in shipped text or asset names.
15. **Melvor Idle is a UX reference only.** Its ideas (a sidebar of
    skills, a page per skill with its actions and progress, a bank) may
    shape ours; its names, its layout to the pixel, its colors, icons and
    art are never copied. A mockup that looks like a screenshot of it is
    wrong.
16. **An agent never starts the game's window**: not `cargo run`, nor a
    `tarrowby-idle` program under `target/` (it is the game, not the tools).

## The layers

- **The rules are pure.** Keep the game's rules in `crates/rules`
  (beside `crates/game`): no I/O, no clock, no floats, no randomness but
  a seeded `SimRng` in the state, and the state changes only through
  commands (`shuyi::core::TurnRules`), so the same seed and commands
  always replay the same game. A grid game's `crates/rules/AGENTS.md`
  has its fence; `shuyi-gates` says what each of its errors wants
  instead.
- Time a rule in turns or steps with `shuyi_core::timer` (`Countdown`,
  `Every`), never with `input.dt()`, which is for what only looks.
- `crates/game` is everything else: the game's data (`files/`), its
  screens, its look, its tools. Only the engine's `shuyi-app` touches
  the window, the files, the audio device and the clock.
- **Graphics are a skin.** A screen builds plain data (a view) and a
  skin paints it. Tests of what happened read the view or the state;
  only tests of a look read cells and colors.
- **Never hard-code a key.** Code reacts to actions (`stages::Action`);
  the keys are the player's, in `files/keymap.ron`, and text names a key
  as `{Confirm}`, which shows the player's own key (`shuyi-input`).
- **Ask `ctx.platform`, never `cfg!`:** offer Quit only where
  `ctx.platform.can_quit()`. Screens read the facts; the rules crate
  never does.

## The gates

Tests are the review, and a change is done when its scenarios pass.
`cargo shuyi verify --guide` says what the game must do, from `play.ron`:
add a scenario there for each new thing it must do.

The suite `it` plays whole nights: run it **once at a time on one
machine**, over all agents and worktrees, with `RUST_TEST_THREADS=4`;
while working, only the tests you need (`cargo test -p tarrowby-idle
--test it plots::`).

Before a push: `cargo fmt --all --check`, `cargo shuyi lint`, `cargo shuyi
verify`, `typos`, and the clippy (`--all-targets -- -D warnings`) and tests
of each crate you touched. The `run-gates` skill has the full list, which
CI runs (`ci-result` is the one required check). Never weaken a gate to
pass it: fix the code (`shuyi-gates`).

## Looking things up

- `cargo shuyi docs <query>` searches the engine's book, skills, examples
  and problem codes at this game's pin: run it before guessing a type's or
  a function's name.
- `cargo shuyi explain <code>` says what a problem code (`error[SH1002]`)
  means. Exit code 2: change the command; 3: fix the setup (`cargo shuyi
  doctor`); 1: it ran and found something wrong.
- `cargo shuyi` alone lists the tools; most take `--json`, whose `limits`
  say what they couldn't determine.

## Which skill for what

Before a task, read its skill's `SKILL.md`; each one's description says
when. The engine's are `shuyi-*` (copied at its version, never edited
here); the rest are the game's own, on top of those. Start with
`work-ticket` for a ticket, `write-ticket` for a new one, `ask-nick` for a
design question, `write-adr` for a technical decision, `run-gates` before a
push, `content-change` for the private files or the GDD, `engine-change`
and `engine-friction` for the engine.

## When the engine is wrong

When the engine, a skill or a tool is wrong or missing something, try one
fix, then stop. Note it in `engine-notes.md` (the command, its answer, what
you expected, the engine's version in `Cargo.lock`) and tell Nick, with the
one-sentence change the `engine-change` skill asks for: an engine ticket or
PR is filed only with his OK. Never work around it silently.

## Ask the developer first

The developer is Nick.

- Before pushing a tag `vX.Y.Z`: it can publish the game. Where a release
  publishes is his choice, and nowhere by default.
- Never publish the draft `vX.Y.Z-debug`, nor attach a debug file anywhere
  a player sees.
- `shuyi new`'s `github` and `agent` answers, and `cargo shuyi repos`, act
  on his GitHub account: only he answers.
- A repository setting, a ruleset, a secret, an app, a label or a
  collaborator (anyone who can write here can read the private files
  through CI): Nick sets it, or approves the exact command first.

## The private files

The writing, art, sounds, design documents (`docs/gdd/`) and research notes
are in a second, private repository, so they can't be copied from this
public one. `cargo shuyi private-assets` checks it out into `private/`
(git-ignored) at the commit `private.rev` names; the build lays
`private/files/` over `crates/game/files/`. The `shuyi-private-files` and
`content-change` skills have the steps. The rules:

- **Never put one of them in this repository**, not even a copy for a test:
  its history, and its workflows' artifacts, are anyone's.
- A change to them is two pull requests: the private one first, then one
  here moving `private.rev` once Nick has merged it. Never push the private
  `main`.
- Run `cargo shuyi check-leaks` before **every commit**, not only before a
  push: a quote a later commit removes is public all the same.
- No job that checks them out caches `target/`, and no workflow uploads an
  artifact that embeds them readable (`export.yml` seals its packages).
- **Bought art and pictures of the game** never go here: no bought file, no
  sheet, cut-out or mockup made from one, no screenshot. A PR's pictures
  (`cargo shuyi frame-png`, `clip`) go in the private repository's
  `docs/pictures/pr/<NNNN>/`, and the PR body links them. `check-leaks`
  doesn't look for pictures: this is on you.

## Map of the repo

| Path | What |
| ---- | ---- |
| `tickets/` | Backlog. `README.md` explains numbering and the lifecycle; `open/` → `done/` |
| `docs/ROADMAP.md` | Milestones, and the requests to Shuyi Engine |
| `docs/adr/` | Technical decisions (read the index) |
| `docs/design/` | Nick's game-design decisions (filled by `00xx` tickets) |
| `LICENSE`, `THIRD_PARTY_ASSETS.md` | Proprietary source-available license; registry of shipped third-party assets |
| `.claude/skills/`, `.agents/skills/` | Skills, and their Codex loaders (`scripts/sync-agent-skills.ps1`) |
| `crates/game/`, `crates/rules/` | The game: its files, screens, look and tools; and its pure rules |
| `docs/architecture.md`, `docs/plan/` | How the game is built; the build plan |
| `balance/`, `play.ron`, `engine-notes.md` | The bots' targets; the scenarios; what the engine lacks |
| `scripts/gallery.sh` | `bash scripts/gallery.sh <folder>` draws every page and state of the game, to look at (never into this repository) |
| `shuyi.ron` | The project file of `cargo shuyi <command>` |
| `private/` | **Git-ignored**: the private repository's checkout (above) |

## Environment

- Nick's machine: Windows 11, Rust with the **GNU** host toolchain and
  MSYS2's mingw-w64 (`.cargo/config.toml`; `cargo shuyi doctor` checks it).
  **No MSVC**: never require it locally. CI builds with it.
- `cargo install --locked <tool>` (cargo-binstall fails to build here).
- Once per clone, `git config core.hooksPath scripts/git-hooks`: a new
  worktree then gets a compressed `target/`.
- **Never write a bare `@word` on GitHub** (PR title or body, commit
  message, comment, release notes): it mentions that user. Put it in
  backticks or drop the `@`.
- **Agents that wait cost the most.** Don't sit through a slow command:
  commit, report and stop, and let a script run it. Read parts of files, cut
  long output, and start a fresh agent for each job.

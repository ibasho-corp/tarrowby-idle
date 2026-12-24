# AGENTS.md

How to work on Tarrowby Idle, for people and coding agents alike. Claude
Code reads it through `CLAUDE.md`.

Tarrowby Idle is a game on [Shuyi Engine](https://github.com/ibasho-corp/shuyi-engine),
made with `shuyi new`. This file holds the rules a game on it keeps; the
skills in `.claude/skills/` hold how to do each task. For the engine
this game builds with, read:

- its book, in Markdown: [`site/content/learn`](https://github.com/ibasho-corp/shuyi-engine/tree/aec2415747a268641d67bf8253ec800192bcdad7/site/content/learn), whose code is in `site/snippets/` at the same commit
- its guides, which kits and modules go with each kind of game: [`docs/guides`](https://github.com/ibasho-corp/shuyi-engine/tree/aec2415747a268641d67bf8253ec800192bcdad7/docs/guides)

**What the game is:** an incremental / idle game built from the skills,
materials and crafts of a sandbox crafting MMO, with a UI that takes heavy
inspiration from Melvor Idle without copying it. "Tarrowby Idle" is
its title (rule 14). Rust; desktop and web. The process is Visions of
Shuyi's, the engine's first game, adapted (ADR-0001).

## Shared instructions and skills

`AGENTS.md` is the shared instruction source. `CLAUDE.md` imports it for
Claude Code; Codex reads it directly. Use the same rules with any model.
Each ticket names its Claude/OpenAI model pair on the `model` line
(`tickets/README.md`). Choose the member for the current harness; effort
is separate. Opus pairs with Sol; Fable pairs with Astra.

The portable workflows and their resources live in `.claude/skills/`.
Codex discovers `.agents/skills/` loaders that read those same workflows.
Edit the shared source, then run `pwsh -File scripts/sync-agent-skills.ps1`;
`-Check` verifies that every loader is current. Run it after updating the
engine skill pack too. These are regular tracked files: no symlinks or
administrator rights are needed. A new chat may be needed to discover
newly added skills.

Use the current harness's tools for questions, plans, shell commands and
optional delegation; a named tool in a workflow describes an operation,
not a requirement to change harnesses. Harness-specific hooks do not run
everywhere: execute the workflow's required checks explicitly. Do not
alter another harness's settings to make a shared instruction work.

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
Read `cargo shuyi verify --guide` first: what the game is, its controls,
how it is won and lost, and its scenarios, from `play.ron`. Add a
scenario there for each thing the game must do. The game is finished
when `cargo shuyi verify --complete` passes: it checks `play.ron`'s
`ship:` bar, each part missing with a code `cargo shuyi explain` reads.

The game's suite `it` plays whole nights and draws thousands of frames: run
it **once at a time on one machine**, over all agents and worktrees, with
`RUST_TEST_THREADS=4`; while working, only the tests you need (`cargo test -p
tarrowby-idle --test it plots::`).

Before a push, run the fast checks, and the clippy and tests of the
crates you touched (the `run-gates` skill has the full list):

```
cargo fmt --all --check
cargo shuyi lint
cargo clippy -p <crate> --all-targets -- -D warnings
cargo test -p <crate>
cargo shuyi verify
typos
```

`lint` covers the keys in code and in text (`check-text`, from
`shuyi.ron`'s `check_text`), and the rules crate's fence where
`shuyi.ron` names it (`rules`, as a grid game's does; else it says so in
its `limits`).
CI (`.github/workflows/ci.yml`) runs the full list on every pull
request: the workspace's clippy and tests, `verify`, `check`, `check
--target all` (read its warnings too), `check-keys`, `lint`,
`check-text`, `check-skills` and `app-info --check`, then `ci-result`,
the one required check. `security.yml` runs cargo-deny, cargo-machete,
typos and zizmor; `codeql.yml` CodeQL. Run one of them here to reproduce
its failure. Never weaken a gate to pass it: fix the code
(`shuyi-gates`).

## Looking things up

- `cargo shuyi docs <query>` searches the engine's book, skills,
  examples and problem codes at this game's pin (`docs play a sound`,
  `docs Sprite`): run it before guessing a type's or a function's name.
- A command that fails with a problem code (`error[SH1002]`): `cargo shuyi
  explain <code>` says what it means and how to fix it. The exit code
  says what to do: 2, change the command; 3, fix the setup (`shuyi.ron`,
  or the toolchain: `cargo shuyi doctor`), then run it again; 1, it ran
  and found something wrong.
- `cargo shuyi` alone lists the tools. The contract's commands (`check`,
  `run`, `verify`, `lint`…) take `--json`, whose `limits` say what it
  couldn't determine; a few others (`check-keys`) don't. `.mcp.json`
  gives coding agents the same tools over MCP (`cargo shuyi mcp`), with
  `start`, `step`, `scene` and `frame_png` to play the game and look at
  it.

## Which skill for what

Before a task, read its skill's `SKILL.md` in `.claude/skills/`. The
engine's (`shuyi-*`, copied at the pin, never edited here):

- the short path, the stages, Linux setup, leaving the short path:
  `shuyi-new-game`;
- the checks and their findings: `shuyi-gates`; tests: `shuyi-test`;
- a screen: `shuyi-screen`; keys, actions, controllers: `shuyi-input`;
- a grid stage: `shuyi-stage-grid`; a real-time one: `shuyi-stage-field`;
- a bug found by playing, a replay: `shuyi-debug-replay`;
- bots and balance: `shuyi-balance-bots`; speed: `shuyi-perf`;
- art: `shuyi-import-art`; animation: `shuyi-animate`;
- the private files: `shuyi-private-files`;
- git's hooks, worktrees and their disk: `shuyi-worktrees`;
- export, release, stores: `shuyi-ship`.

The game's own, on top of those:

- a ticket: `work-ticket`; a new ticket: `write-ticket`;
- a design question for Nick: `ask-nick`; a technical decision: `write-adr`;
- this game's gates: `run-gates` (on `shuyi-gates`);
- a change to the private files or the GDD: `content-change` (on
  `shuyi-private-files`);
- the engine needs a change: `engine-change`; code far bigger than the
  job: `engine-friction`;
- a look back over many PRs: `retro`.

`cargo shuyi add <module>` adds a module's skill. `cargo shuyi
check-skills .claude/skills` checks every skill (CI runs it).

## When the engine is wrong

When the engine, a skill or a tool is wrong or missing something (a
skill names a command that doesn't exist, `docs` contradicts the code, a
tool crashes, or fails and says nothing of why), try one fix, then
stop. Add a note to `engine-notes.md` at the game's root: the command,
its answer, what you expected, and the engine's revision (the commit
after the `#` of `shuyi`'s `source` in `Cargo.lock`). Tell Nick, with the
one-sentence change the `engine-change` skill asks for: an engine ticket
or PR is filed only with his OK, by that skill. Never work around it
silently.

## Ask the developer first

The developer is Nick.

- Before pushing a tag `vX.Y.Z`: it can publish the game (itch.io,
  `PUBLISH_ON_GITHUB`). Where a release publishes is the owner's choice,
  and nowhere by default.
- Never publish the draft `vX.Y.Z-debug`, nor attach a debug file
  anywhere a player sees.
- `shuyi new`'s `github` question and its `agent` answer, and `cargo
  shuyi repos`: they act on the developer's GitHub account. Only they
  answer.
- A repository setting, a ruleset, a secret, an app or a label: Nick sets
  it, or approves the exact command first.

## The private files

Tarrowby Idle's writing, art and sounds are kept in a second, private
repository, https://github.com/ibasho-corp/tarrowby-idle-assets.git, so they can't be copied from this public
one (`shuyi.ron`'s `private_assets`). **Never put one of them in this
repository**, not even a copy for a test: a public repository's history,
and its workflows' artifacts, are anyone's.

- `cargo shuyi private-assets` checks it out into `private/`
  (git-ignored) at the commit `private.rev` names. Its `files/` holds
  files at the path they have in `crates/game/files/`
  (`private/files/sprites/hero.png` ↔ `crates/game/files/sprites/hero.png`);
  its `music/` the tracks, copied to `music/` here and never embedded (ADR-0014);
  its `docs/` the design documents (the GDD in `docs/gdd/`) and research
  notes, which no build reads; `--library` brings `library/` too, the
  bought packs as they came.
- The build lays `private/files/` over `crates/game/files/` whenever the
  checkout is there: a private file replaces the public one at its path,
  and a file only there is added. Without the checkout, the game builds
  and runs on its public files. After the first checkout, a build made
  before it is caught by `the_private_files_are_the_checkouts` test,
  which says to run `cargo clean -p tarrowby-idle`.
- A change to them is two pull requests: one in the private repository,
  then one here moving `private.rev` with `cargo shuyi private-assets
  --pin` once the first is merged into its `main`. The
  `shuyi-private-files` skill (`.claude/skills/shuyi-private-files/`)
  has the steps: a branch there made with `--no-track`, never a push to
  its `main`, and what to do when two pull requests both move the pin.
  This game's additions are in the `content-change` skill.
- CI checks them out before the gates (`.github/actions/private-files`),
  with the secret `PRIVATE_ASSETS_KEY` (`cargo shuyi repos` makes it, with
  the repositories: it acts on the developer's GitHub account, so ask
  them before running it): the gates read the real game. A
  playtest workflow passes the secret to the engine's, by name, so the
  bots play them too. A fork's or Dependabot's pull request builds on
  the public files. Anyone with write access to this repository can read
  the private one through CI: ask the developer before suggesting a
  collaborator. No job that checks them out caches `target/`, and no
  workflow may upload an artifact that embeds them readable: on a tag,
  `export.yml` seals each package with `PRIVATE_ASSETS_KEY` before its
  upload (a private repository's go as they are), and only the release's
  jobs open them. The release itself is a draft unless the owner asks
  for a public one. A release's dry run builds without uploading, and
  warns and builds on the public files without the key.
- `cargo shuyi run --watch` watches `private/files/` too.
- `cargo shuyi check-leaks`, which CI runs, fails on a tracked file that
  quotes a line of the private scripts or a row of the private maps, and
  on a job with the private files that caches `target/` or uploads an
  artifact `shuyi.ron`'s `private_assets.leaks.uploads` doesn't allow. It
  names places only, never the text. Run it before every commit, not
  only before a push: a push sends every commit, and CI's run and one
  before the push read only the last, so a quote a later commit removes
  is public all the same.
- **Bought art and pictures of the game:** bought files never go in this
  repository, and neither does a picture that hands the art out (a sheet,
  a cut-out sprite, a mockup pasted together from the files). No picture
  of the game is committed here either, not even a screenshot: the
  repository is public and pictures can be scraped to clone the look. A
  PR's pictures (`cargo shuyi frame-png`, `clip`) go in the private
  repository's `docs/pictures/pr/<NNNN>/`, and the PR body links them
  there. `check-leaks` doesn't look for pictures: this is on you.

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

- Nick's machine: Windows 11, Rust with the **GNU** host toolchain; **no
  MSVC**. Never require MSVC locally. CI builds with MSVC on GitHub's
  Windows runners.
- Local builds need MSYS2's mingw-w64 toolchain (`winget install -e --id
  MSYS2.MSYS2`, then `pacman -S mingw-w64-x86_64-gcc
  mingw-w64-x86_64-lld`): rustup's self-contained GNU linker lacks import
  libraries macroquad needs. `.cargo/config.toml` points the
  `x86_64-pc-windows-gnu` linker at the MSYS2 install and links with its
  lld (`cargo shuyi doctor` checks it).
- Use `cargo install --locked <tool>` (cargo-binstall fails to build here).
- Once per clone, `git config core.hooksPath scripts/git-hooks` (`cargo
  shuyi repos` sets it): its `post-checkout` gives every new worktree an
  NTFS-compressed `target/`. `cargo shuyi doctor` checks it.
- Git remote: `https://github.com/ibasho-corp/tarrowby-idle` (public).
- **Never write a bare `@word` on GitHub** (PR title or body, commit
  message, comment, release notes): GitHub turns it into a mention of that
  user, and generated release notes then list them as a contributor. Put
  it in backticks or drop the `@`. Only mention a real person on purpose.

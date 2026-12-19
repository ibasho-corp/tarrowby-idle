# AGENTS.md

How to work on Wurmvor Idle, for people and coding agents alike. Claude
Code reads it through `CLAUDE.md`.

Wurmvor Idle is a game on [Shuyi Engine](https://github.com/ibasho-corp/shuyi-engine),
made with `shuyi new`. This file holds the rules a game on it keeps; the
skills in `.claude/skills/` hold how to do each task. For the engine
this game builds with, read:

- its book, in Markdown: [`site/content/learn`](https://github.com/ibasho-corp/shuyi-engine/tree/aec2415747a268641d67bf8253ec800192bcdad7/site/content/learn), whose code is in `site/snippets/` at the same commit
- its guides, which kits and modules go with each kind of game: [`docs/guides`](https://github.com/ibasho-corp/shuyi-engine/tree/aec2415747a268641d67bf8253ec800192bcdad7/docs/guides)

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

Before a push, run the fast checks, and the clippy and tests of the
crates you touched:

```
cargo fmt --all --check
cargo shuyi lint
cargo clippy -p <crate> --all-targets -- -D warnings
cargo test -p <crate>
cargo shuyi verify
```

`lint` covers the keys in code and in text, and the rules crate's fence
where `shuyi.ron` names it (`rules`, as a grid game's does; else it says
so in its `limits`).
CI (`.github/workflows/ci.yml`) runs the full list on every pull
request: the workspace's clippy and tests, `verify`, `check`, `check
--target all` (read its warnings too), `check-keys` and `lint`. Run one
of them here to reproduce its failure. Never weaken a gate to pass it:
fix the code (`shuyi-gates`).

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
  couldn't determine; a few others (`check-keys`) don't. `cargo shuyi mcp install`
  gives coding agents the same tools over MCP, with `start`, `step`,
  `scene` and `frame_png` to play the game and look at it.

## Which skill for what

Before a task, read its skill's `SKILL.md` in `.claude/skills/`:

- the short path, the stages, Linux setup, leaving the short path:
  `shuyi-new-game`;
- the checks and their findings: `shuyi-gates`; tests: `shuyi-test`;
- a screen: `shuyi-screen`; keys, actions, controllers: `shuyi-input`;
- a grid stage: `shuyi-stage-grid`; a real-time one: `shuyi-stage-field`;
- a bug found by playing, a replay: `shuyi-debug-replay`;
- bots and balance: `shuyi-balance-bots`; speed: `shuyi-perf`;
- art: `shuyi-import-art`; text and dialogue: `shuyi-dialogue`;
- git's hooks, worktrees and their disk: `shuyi-worktrees`;
- export, release, stores: `shuyi-ship`.

`cargo shuyi add <module>` adds a module's skill. `cargo shuyi
check-skills .claude/skills` checks a skill the game writes for itself.

## When the engine is wrong

When the engine, a skill or a tool is wrong or missing something (a
skill names a command that doesn't exist, `docs` contradicts the code, a
tool crashes, or fails and says nothing of why), try one fix, then
stop. Add a note to `engine-notes.md` at the game's root: the command,
its answer, what you expected, and the engine's revision (the commit
after the `#` of `shuyi`'s `source` in `Cargo.lock`; for a game built
from an engine folder, `git rev-parse HEAD` in that folder). Tell the developer: they decide whether
to report it. Never work around it silently, and never file a report
yourself.

## Ask the developer first

- Before pushing a tag `vX.Y.Z`: it can publish the game (itch.io,
  `PUBLISH_ON_GITHUB`). Where a release publishes is the owner's choice,
  and nowhere by default.
- Never publish the draft `vX.Y.Z-debug`, nor attach a debug file
  anywhere a player sees.
- `shuyi new`'s `github` question and its `agent` answer, and `cargo
  shuyi repos`: they act on the developer's GitHub account. Only they
  answer.

## The private files

Wurmvor Idle's writing, art and sounds are kept in a second, private
repository, https://github.com/ibasho-corp/wurmvor-idle-assets.git, so they can't be copied from this public
one (`shuyi.ron`'s `private_assets`). **Never put one of them in this
repository**, not even a copy for a test: a public repository's history,
and its workflows' artifacts, are anyone's.

- `cargo shuyi private-assets` checks it out into `private/`
  (git-ignored) at the commit `private.rev` names. Its `files/` holds
  files at the path they have in `crates/game/files/`
  (`private/files/sprites/hero.png` ↔ `crates/game/files/sprites/hero.png`);
  its `docs/` the story and design documents, which no build reads;
  `--library` brings `library/` too, the bought packs as they came.
- The build lays `private/files/` over `crates/game/files/` whenever the
  checkout is there: a private file replaces the public one at its path,
  and a file only there is added. Without the checkout, the game builds
  and runs on its public files. After the first checkout, a build made
  before it is caught by `the_private_files_are_the_checkouts` test,
  which says to run `cargo clean -p wurmvor-idle`.
- A change to them is two pull requests: one in the private repository,
  then one here moving `private.rev` with `cargo shuyi private-assets
  --pin` once the first is merged into its `main`. The
  `shuyi-private-files` skill (`.claude/skills/shuyi-private-files/`)
  has the steps: a branch there made with `--no-track`, never a push to
  its `main`, and what to do when two pull requests both move the pin.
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

---
id: "0699"
title: The engine comes from crates.io, at its released version
type: infra
milestone: M2 All skills
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0640"]
nick_input: none
completed: 2026-12-25
---

# 0699 — The engine comes from crates.io, at its released version

## Context

Shuyi Engine 0.1.0 is on crates.io since 2026-12-25 (engine#2005). It is
the engine's commit `b8ca28e8ce03cc6c914e6eef8ba9c6b5592cf760`, its tag
`v0.1.0`. This game takes the engine from its git repository at a commit,
which was meant to last "until its first release on crates.io"
(`Cargo.toml`, `deny.toml`). Visions of Shuyi has the same move as its
ticket 1766 (ibasho-corp/visions-of-shuyi#1106).

Ours is smaller. This game has no command that moves the pin, no watcher
of the engine, no ledger and no report to the engine's release: ticket
0104 plans the first and the third.

**When.** `main` pins `aec2415`, and 0.1.0 is more than a hundred engine
changes past it. Ticket 0640 makes that move, with what it asks of the
game, and comes with the pull requests of version 0.6.0; its file isn't
in `tickets/` before them. It ends at `8518315`, two commits before the
release, and those two change the engine's release pages, its skills and
its `shuyi new` template: no code that this game runs.

**What names the revision or a git source today:**

- `Cargo.toml`: the `rev` of `shuyi`, `shuyi-cli`, `shuyi-app`,
  `shuyi-assets` and `shuyi-core`, and the comment over them. The patch of
  `quad-alsa-sys` at its end goes with 0640: the old sound library that
  needed it has left the engine, and the released crates don't bring it.
- `Cargo.lock`: the sources of the engine's 14 packages.
- `deny.toml`: the comment over `allow-git`.
- `AGENTS.md`: the links to the engine's book and guides at a commit, "the
  commit after the `#` of `shuyi`'s `source`" (*When the engine is
  wrong*), and "copied at the pin".
- `engine-notes.md`: the same words in its head. Each note names the
  revision it was seen at.
- `docs/architecture.md`: "Engine pin" in its head, and the example of the
  dependencies.
- Our own skills: `engine-change` (what the pin is, the local checkout's
  patch, the move of the pin) and `work-ticket` (whether the pin has an
  engine ticket).
- `tickets/README.md` (`Cargo.toml`'s `rev`), and the open tickets 0104,
  0109 and 0111.
- `.github/workflows/engine-changes.yml` reads the pin from `Cargo.lock`
  through `cargo shuyi changes`, which takes a commit or a release.
- `.github/dependabot.yml` names no engine. With the engine on crates.io,
  Dependabot starts to offer its versions among the other crates', without
  the skills and links that move with them.

## Nick input

None. Nick asked for the move on 2026-12-25.

## Scope

**In:**
- **The version.** The five crates in `[workspace.dependencies]` name one
  exact version, `"=0.1.0"`, with their features as they are.
  `Cargo.lock` takes every engine package from crates.io.
- **An engine commit that isn't released yet, when a ticket needs one.**
  The game never waits on the engine (AGENTS.md rule 9). So `main` may
  build on a commit of the engine's `main` between two releases, by a
  committed patch at the end of the root `Cargo.toml`:

  ```toml
  [patch.crates-io]
  shuyi = { git = "https://github.com/ibasho-corp/shuyi-engine", rev = "<commit>" }
  shuyi-cli = { git = "https://github.com/ibasho-corp/shuyi-engine", rev = "<commit>" }
  shuyi-app = { git = "https://github.com/ibasho-corp/shuyi-engine", rev = "<commit>" }
  shuyi-assets = { git = "https://github.com/ibasho-corp/shuyi-engine", rev = "<commit>" }
  shuyi-core = { git = "https://github.com/ibasho-corp/shuyi-engine", rev = "<commit>" }
  ```

  - All engine crates that `Cargo.toml` names, at one `rev`: the others
    follow them. One left out gives a build with two engines, and Cargo
    says nothing of it.
  - Cargo uses a patch only when the version there meets the one asked
    for. If that commit has another version, the five versions follow it.
  - The next release ends it: the patch goes and the versions name the
    release.
- **A local checkout of the engine** is patched the same way:
  `.cargo/engine-patch.toml` (git-ignored) has `[patch.crates-io]` with a
  `path` for each of the five.
- **The words** in the files listed above. `allow-git` keeps the engine's
  address, for the patch.
- **`engine-changes.yml` and `cargo shuyi changes`** work with a release as
  the pin.
- **Dependabot** leaves the engine's versions to `engine-changes.yml`.
- **The engine's skill pack** as the release has it.
- **The open tickets** 0104, 0109 and 0111, where their steps no longer
  fit.

**Out (do not do):**
- A newer engine than 0.1.0, or anything new from it.
- The commands and the ledger of ticket 0104.
- Any change to the engine. When a published crate lacks something the
  repository has, it is a note in `engine-notes.md`, and Nick is told.

## Implementation steps

1. Keep the answers of `cargo tree -e normal` from before, for the desktop,
   Linux and the web, with and without `--features tools`.
2. The five versions, then `cargo update -p shuyi -p shuyi-cli -p shuyi-app
   -p shuyi-assets -p shuyi-core`. Compare the trees.
3. Try the patch both ways, a commit and a checkout, and take it away
   again: `Cargo.lock` must come out as it was.
4. Try what reads the engine's files: `cargo shuyi docs`, `changes`,
   `doctor`, `check`, `verify`, `modules`, and `export --plan`.
5. The skill pack, then our own skills, the documents and the tickets, and
   `pwsh -File scripts/sync-agent-skills.ps1`.
6. The desktop and web builds, `cargo deny check`, and the `run-gates`
   skill.

Estimated size: about 350 changed lines without `Cargo.lock` (this file's
notes included), nearly all of them words.

## Acceptance criteria

- [x] `Cargo.toml` names the five engine crates at one exact version, and
      every engine package in `Cargo.lock` comes from crates.io.
- [x] `cargo tree -e normal` differs in the source of the engine's crates
      and in nothing else, on the desktop, Linux and the web.
- [x] A build on a patch to a commit has every engine package from that
      commit, and `Cargo.lock` is the same as before once the patch is gone.
- [x] The desktop and web builds start, and no snapshot, save or replay
      changes.
- [x] `cargo shuyi changes` answers with the release as the pin.
- [x] `cargo deny check` passes.
- [x] No page or skill of ours says that the game can only build on a git
      revision.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md
      rule 11), or the ticket changes no game system (this one changes
      none).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- No new ones: the whole suite, `cargo shuyi verify`, and the two builds.

## Completion notes

- **Nothing the game runs on changed.** The published crates were compared
  with the engine's tag file by file: the code is the same. `cargo tree` for
  the desktop, Linux and the web, with and without the tools, differs in
  where the engine comes from and in nothing else.
- **The tools find what they need in the packages.** `docs`, `modules`,
  `explain`, `doctor`, `check --target all` and `export --plan` answer as
  they did on the repository, and `cargo shuyi changes` says that 0.1.0 is
  the newest engine. So `engine-changes.yml` needed no change.
- **The patch was tried** with a commit, with a checkout, and with one of
  the five crates left out: Cargo then builds two engines and says nothing.
  The `engine-change` skill says so (§3 and §4). Ticket 0104's `--check` is
  to catch it.
- **Dependabot** is told to leave the engine's versions alone, but for a
  security fix: a move brings skills and links that it doesn't know of.
- `cargo deny check` passes, and warns that the engine's repository is
  allowed and unused. It stays allowed for the patch.
- No ADR said that the engine is pinned by revision, so none is amended.
  The rule for a patch is in the `engine-change` skill.
- Ticket 0111 needed no change.
- The notes in `engine-notes.md` keep the commit each was seen at.
- **Builds.** The desktop program is as big as before, the web's 240 bytes
  bigger (of 13 MB), and the packed files are the same byte for byte. The
  web build plays in a browser without a window, also after a reload.

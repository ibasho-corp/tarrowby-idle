---
name: shuyi-worktrees
description: Use when starting work in a new git worktree of a game, setting up a clone, or when the disk is low. Covers seeding a new worktree's build (`cargo shuyi seed-target --into`), trimming idle worktrees' build caches (`cargo shuyi trim-targets`) and git's hooks. Not for removing, pruning or archiving a worktree, which it never does.
license: MIT OR Apache-2.0
metadata:
  version: "1.0"
---

# A game's worktrees

A coding agent often works in a git worktree of its own, and an agent
running many tasks makes many: Claude Code under `.claude/worktrees/`,
Codex under `~/.codex/worktrees/`. Both are plain `git worktree`s, so
`git worktree list` lists them and the two commands here work on them
alike. Each worktree has its own `target/`, a few gigabytes, and builds
everything from nothing the first time. Two commands keep that in
check:

- `cargo shuyi seed-target --into <worktree>` starts a new worktree's
  `target/` from a warm one: the third-party crates' compiled output
  hard-linked (it takes no disk of its own), the game's own crates left
  to build fresh with the new worktree's paths. Its first build then
  compiles the game's crates, not every dependency.
- `cargo shuyi trim-targets` deletes the incremental caches of the idle
  worktrees' `target/` (no build in 3 days), about half of each. Cargo
  still finds those builds fresh: only the first edit there is slower.

Neither ever removes, prunes or archives a worktree, nor deletes
anything outside a `target/`. Both act on the worktrees of the game's own
git repository. In a game not in git yet, `trim-targets` has nothing to
trim and says so (exit 0); `seed-target` is refused (`SH1010`).

## When to use it

- **Seed:** in a new worktree, before its first build.
- **Trim:** when the disk runs low, or now and then; never as a step
  of every check.
- **Hooks:** once per clone (below).

## When not to

- Removing, pruning or archiving a worktree: that is the person's call,
  or the harness's, never this skill's.
- A worktree that has built already: seeding it gains little. It is
  safe (the seed keeps what is there), only slower than nothing.
- A worktree on another volume than the main checkout (`SH3017`): skip
  the seed, and let it build from nothing.

## Steps

1. **Seed the new worktree, from the main checkout.** Run in the new
   worktree, the lines below find the main checkout (the first line of
   `git worktree list --porcelain`) and run the seed there, with `--into`
   the new worktree. It runs in the warm checkout because `cargo shuyi`
   first builds the game's tool program where it runs, and in the new
   worktree that is the slow build the seed saves.

   In Bash:

   ```bash
   main=$(git worktree list --porcelain | sed -n '1s/^worktree //p')
   (cd "$main" && cargo shuyi seed-target --into "$OLDPWD")
   ```

   In PowerShell:

   ```powershell
   $main = (git worktree list --porcelain | Select-Object -First 1) -replace '^worktree ', ''
   $here = (Get-Location).Path
   Push-Location $main; cargo shuyi seed-target --into $here; Pop-Location
   ```

   It says what it linked, copied, kept and left to rebuild. The new
   worktree's `target/` may already hold a build started as the session
   began (the engine's MCP server builds there): the seed keeps it and
   adds the rest. It refuses while a cargo build runs in either worktree
   (`SH3016`): wait for it, then run it again.

2. **Build in the new worktree.** `cargo test --workspace --no-run`
   compiles the game's own crates (and the engine's, which are the
   game's path dependencies when it builds from a checkout of the
   engine), and few or no third-party crates.

3. **Trim when the disk runs low, or now and then,** from any worktree
   of the game:

   ```bash
   cargo shuyi trim-targets --dry-run
   cargo shuyi trim-targets
   ```

   `--dry-run` says what each worktree would lose, with its `target/`'s
   size, and deletes nothing. Each worktree gets a line: trimmed, or why
   it was left alone (this one, no `target/`, a build running, built in
   the last days). With `--json`, the answer's `result` holds the lines
   (`worktrees`) and the counts (`idle`, `kept`, `freed` in bytes).

4. **When the disk is still low,** go further:

   - `--idle-days 1` counts a worktree idle after one day, not three;
   - `--stale-hashes` also deletes the older builds of a crate that no
     build read in those days: its files in `deps/`, or its units'
     folders in `build/<package>/`;
   - `--merged` empties all of `target/` of a worktree on a branch with
     commits of its own merged into `origin/main` (or whose pull request
     is merged, when `gh` is installed). A branch made from `origin/main`
     with no commit yet is never merged, so a session's fresh worktree
     keeps its build. The worktree itself stays.

## Git's hooks

Set git's hooks once per clone, from the game's root (`cargo shuyi
repos` and `scripts/setup-linux.sh` do it, by the rule below), in a game that has
`scripts/git-hooks` (`shuyi new` writes it; with none, set nothing).
First read what the clone has, with `git config core.hooksPath`:

- `scripts/git-hooks`: already set, nothing to do.
- another folder (`.githooks`): the developer's own hooks. Leave it.
- nothing: look in the folder `git rev-parse --git-path hooks` names (in
  a linked worktree `.git` is a file and the hooks are the main
  checkout's, so ask git rather than reading `.git/hooks`). A file there
  not ending in `.sample` is a hook of the developer's: leave the clone
  as it is. With none, set it.

When you leave it, tell the developer that the game's hooks don't run
there until they copy their own into `scripts/git-hooks`, leaving the
folder they came from, which other clones may share (combining any
of the same name, a `post-checkout` of theirs with the game's) and then
set the path to it, as below.

```bash
git config core.hooksPath scripts/git-hooks
```

Its `post-checkout` hook, on Windows, compresses a new worktree's
`target/` with NTFS: about half the disk, no slower. `cargo shuyi
doctor` reports, as optional checks, hooks that aren't set and a
`target/` without the compression, each with the line that fixes it.
It gives the line for the hooks only where the rule above sets the path;
in a clone with hooks of the developer's it says they are kept instead.

## Where it looks

The trim reads each worktree's `target/` for cargo's profile folders:
`target/debug`, `target/release`, a triple's
`target/<triple>/<profile>`, and the web build's
`target/wasm32-unknown-unknown/release`. A folder inside `target/` that
is a target folder of its own (it holds cargo's `.rustc_info.json`) is
another build's, and left alone. The seed covers the host's
`target/debug/` only, the folder the tests and the tools build in.

Both read either of cargo's layouts of a profile folder. The pinned Rust
(1.100 and later) builds in the build-dir layout: one folder per unit,
`build/<package>/<hash>/`, with its `fingerprint/` and its compiled
output in `out/`. An older cargo built in the old one: `deps/` and
`.fingerprint/`. A worktree's last build is its newest fingerprint of
either. The seed copies only the layout the warm checkout was last
built in, so the old files an older cargo left there stay out of the
new worktree.

## When it fails

Branch on the answer's `code`, never its message:

- `SH1010`: the game is in no git repository of its own: `git init`,
  or `cargo shuyi repos`, first.
- `SH0007`: `--into` names a folder that is no worktree of the game's
  repository: make it with `git worktree add`, and pass its folder.
- `SH0008`: `--into` names the worktree the command runs in: run it in
  the main checkout instead.
- `SH1011`: the checkout it runs in has never built, or its `target/`
  holds no third-party units (cleaned): build there first, or run it
  in one that has.
- `SH3016`: a cargo build is running in one of the two worktrees: wait,
  then run it again.
- `SH3017`: the two worktrees are on different volumes: skip the seed.
- `SH0001`: a wrong flag: the answer says which, with the usage.

## Worked example

[`example.ron`](example.ron) runs on a new `blank` game, put in git:
`trim-targets --dry-run` finds one worktree, the one it runs in, and
trims nothing; `seed-target --into` a folder that is no worktree is
refused with `SH0007`, and `--into` the game's own folder with
`SH0008`. A real seed needs a second worktree with a build, which the
example doesn't make: the steps above are that run.

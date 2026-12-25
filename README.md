# Tarrowby Idle

An idle game about a workshop: gathering, crafting, cooking and a little
fighting, played with the mouse. Made on
[Shuyi Engine](https://github.com/ibasho-corp/shuyi-engine).

```
cargo run -p tarrowby-idle       # run it
cargo test --workspace       # its tests
cargo shuyi                  # the engine's tools on it (AGENTS.md)
cargo shuyi web              # its web page, in dist/web/ (serve it over HTTP)
bash scripts/web-build.sh    # the web page for players, one zip in dist/export/web/
```

## Layout

| Path | What |
| ---- | ---- |
| `crates/game/src/lib.rs` | The game: its name, its files, its data type and its screens |
| `crates/game/src/main.rs` | Runs it in a window |
| `crates/rules/` | The rules: pure, deterministic, no clock and no files |
| `crates/game/build.rs` | Names the folders the program embeds: `files/`, and the private files' `private/files/` when it is there; copies the music to `music/`, where the game plays it from; and links the binary for the web: the page's JS plugins are left as imports (`cargo shuyi web`) |
| `crates/game/src/title.rs` | The title, the first screen: Continue, New game, Quit |
| `crates/game/src/shell/`, `pages/`, `skin/` | The game's one screen, its pages, and what paints them |
| `crates/game/examples/tools.rs` | The program `cargo shuyi` runs the game's tools in |
| `crates/game/files/` | Embedded: the content, the palette, the English text, the sounds and the fonts; a release export (`cargo shuyi export <target> --release`) ships them baked into `<package>.pack` beside the program |
| `files-src/ter-u16n.bdf` | The font the atlas in `crates/game/files/font/` is made from (`cargo shuyi font-atlas`) |
| `crates/game/tests/` | The game played through the engine's Harness, and through its tools |
| `docs/`, `tickets/` | Design, architecture, decisions; the backlog |
| `balance/`, `play.ron` | The pace the bots are held to; the game's scenarios |
| `shuyi.ron` | The project file of the engine's tools |
| `AGENTS.md` | How to work on the game, for people and agents |
| `.claude/skills/` | The engine's skills for coding agents: how to do each kind of task on the game |
| `scripts/setup-linux.sh` | Sets up Linux to build the game: the C linker, `pkg-config`, the system libraries and the pinned Rust (`bash scripts/setup-linux.sh`) |
| `.devcontainer/` | A dev container (or a GitHub Codespace) set up by that script |
| `scripts/git-hooks/post-checkout` | Git's hook: on Windows, compresses a new worktree's `target/` with NTFS, about half the disk, no slower |

It is on the engine's short path; `AGENTS.md` says how it grows past it.

## Putting the game on GitHub

```
cargo shuyi repos --dry-run  # what it would make, changing nothing
cargo shuyi repos            # make it
```

`cargo shuyi repos` puts the game on GitHub with [`gh`](https://cli.github.com),
GitHub's command-line tool, signed in to your account (`gh auth login`). It
creates a repository on your account named from the game, public by default
(GitHub's CI is free there; `--visibility private` otherwise), and pushes the
game to it. A game with private files also gets the private repository
`shuyi.ron`'s `private_assets` names, with a README and its folders, the game
pinned to it and its files checked out, and the read-only deploy keys and the
secret `PRIVATE_ASSETS_KEY` its CI reads them with. What is there already is
left alone: run it again to finish what a failure left, or with `--new-keys`
to replace the keys. `cargo shuyi repos --help` says the rest.

It also sets git's hooks to `scripts/git-hooks`, unless the clone has hooks
of your own: `core.hooksPath` naming another folder, or a hook in git's own
hooks folder (`git rev-parse --git-path hooks`) that isn't a `.sample`. Those
are kept, and it says so; so does `scripts/setup-linux.sh`. In a clone with
none, set them once, from the game's root:

```
git config core.hooksPath scripts/git-hooks
```

On Windows its `post-checkout` hook then compresses each new worktree's
`target/` (`git worktree add`), which halves the disk a coding agent's many
worktrees take. `cargo shuyi doctor` says when the hooks or the compression
are missing, and how to add them; it gives the line above only where no hook
of yours would be lost.

## Releasing

A pushed tag `vX.Y.Z` releases the game (`.github/workflows/release.yml`):
the gates, then a package for each target CI builds, each on its own
system, then a GitHub Release of the tag with every package and
`SHA256SUMS`. It publishes nowhere until you say where:

- **The release is a draft,** which only people who can change the game
  see. Press Publish on it, or download its files for a store. To publish
  every release on GitHub, a free download for anyone, set the repository
  variable `PUBLISH_ON_GITHUB` to `true`. A private repository's release
  is published, and private.
- **The debug files** (each program before stripping, for crash reports)
  go in a draft of their own, `vX.Y.Z-debug`, which nothing publishes:
  `gh release download vX.Y.Z-debug` fetches them. Never publish it.
- **itch.io,** below, is an option you turn on.

1. Set the version: `app.version` in `shuyi.ron` when the game sets one,
   else `[workspace.package]`'s `version` in `Cargo.toml`. Then run
   `cargo shuyi app-info`, and commit.
2. `cargo shuyi export --plan` lists the packages and where CI builds
   them; `--tag vX.Y.Z` says whether a tag names the version.
3. Tag it, with the release's notes as the tag's message, and push the
   tag:

   ```
   git tag -a vX.Y.Z -m "What changed"
   git push origin vX.Y.Z
   ```

   A version with a pre-release part (`1.2.0-beta.1`) is a prerelease.

**A dry run:** in the repository's Actions tab, run the Release workflow
on a branch: the gates and the packages, with no release.

**Repository variables** are on GitHub's repository page: Settings,
Secrets and variables, Actions, the Variables tab, New repository
variable.

**itch.io:** set the repository variable `ITCH_GAME` to `user/game`, and
the repository secret `BUTLER_API_KEY` to a key of your itch.io account
(`butler login`, or the account's API keys). Each release but a
prerelease then pushes each package to its channel (`windows`, `linux`,
`macos`, `web`) with butler. On the game's itch.io page, set the `web`
channel's file to "This file will be played in the browser" once.

**macOS:** the `.app` is signed ad hoc, with no Developer ID, so macOS
stops it the first time: the player opens it from System Settings,
Privacy & Security (the package's `HOW-TO-OPEN.txt` says how).

**Checking a package:** on a public repository each file is attested:
`gh attestation verify <file> --repo <owner>/<repo>` says it was built
by this repository's release workflow.

## Art and licenses

The fonts are Terminus, Almendra and Lora, each under the SIL Open Font
License 1.1 (their licences are beside them, in `crates/game/files/font/` and
`crates/game/files/fonts/`); [`THIRD_PARTY_ASSETS.md`](THIRD_PARTY_ASSETS.md)
lists everything the game ships that others made. Terminus's atlas in
`crates/game/files/font/` was made from `files-src/ter-u16n.bdf` by the
engine's `font-atlas`. `cargo shuyi check` names a character of the text
the atlas lacks, and `cargo shuyi font-atlas files-src/ter-u16n.bdf
crates/game/files/font` adds it if the font has it.

## The private files

The game's writing, art and sounds are in a private repository,
https://github.com/ibasho-corp/tarrowby-idle-assets.git, and never in this one. With access to it:

```
cargo shuyi private-assets       # check it out into private/, at the commit private.rev names
cargo shuyi private-assets --pin # after a change there is merged into its main: move private.rev
```

The build lays `private/files/` over `crates/game/files/` whenever the
checkout is there; without it, the game builds and runs on its public
files. A release ships the private files inside the program, or in its
pack: so a tag's release is a draft unless you publish it (README's
*Releasing*), and the packages pass between its jobs sealed with
`PRIVATE_ASSETS_KEY`, so this public repository's artifacts never hold
them readable.

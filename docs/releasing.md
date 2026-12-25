# Where the builds go

A build with the private files never becomes a GitHub artifact as it is:
anyone can download a public repository's. How a release is cut is in the
[README](../README.md), *Releasing*.

| Build | Where | Who can open it | How |
| ----- | ----- | --------------- | --- |
| The game for playtesters, on the web and for Windows: private files, no cheats | the playtest page: itch.io `ITCH_PLAYTEST_PROJECT`, channels `web` and `windows` | whoever has the page's password | `playtest-itch.yml`, on each push to `main` and by hand; `scripts/playtest-push.mjs` from a machine |
| A release's packages | a draft release on GitHub, and `ITCH_GAME` on itch.io once it is set | whoever can change the repository | `release.yml`, on a tag |

## The playtest page

`playtest-itch.yml` builds each target and pushes it in the same job. Without
the secret or the variable below it builds, says it didn't publish, and stays
green. Pushes to `main` in a row upload only the last.

**An older build never replaces a newer one**, since a save made in a newer
version must not meet an older game. `scripts/playtest-push.mjs` reads the
build's version from its program and every channel's version from the page
(`butler --json status`), and pushes only when the build's is the same or
higher. Else it says "The page has 0.6.0, this build is 0.4.0: not pushed" and
stays green. If it can't read the page, it pushes nothing and fails.

- butler sees only what butler pushed. The first build was uploaded by hand on
  the site, so the workflow's `FIRST_VERSION` names the lowest version it
  pushes: above the one uploaded by hand. After another upload by hand, raise it.
  A merge to `main` below it says so and builds nothing.
- The automatic push starts with 0.5.1: the versions after 0.5.0 fill the page's
  frame.
- The version is `Cargo.toml`'s. When a version comes to `main` in several
  pull requests, the last one raises the number.

### Once, on itch.io

1. **Create new project**, **Kind of project: HTML**.
2. **Visibility & access: Restricted**, tick **Also allow a password to view
   page**, and type a password used for nothing else.
3. The question on generative AI: **Yes**, with **Graphics**, **Sound**,
   **Text & Dialog** and **Code**. The music is by people.
4. After the first build is up: tick **This file will be played in the
   browser** for the `web` upload, set the viewport to **1280 × 720**, tick
   **Fullscreen button**; tick **Windows** for the `windows` upload. **Save**.
   A build uploaded by hand is an upload of its own: once butler's `web` is
   there and plays, delete the one made by hand.

Then, from a clone of this repository (the second command asks for the key,
from itch.io's **Settings → API keys**, so it stays out of the shell's
history):

```bash
gh variable set ITCH_PLAYTEST_PROJECT --body "<user>/<project>"
gh secret set BUTLER_API_KEY
```

### A push from a machine

With [butler](https://itch.io/docs/butler/) on the `PATH` and `butler login`
done once. The web build needs Python 3, and `wasm-opt` from
[Binaryen](https://github.com/WebAssembly/binaryen) on the `PATH`, which takes
about four minutes on Windows, where it runs on one core (`.cargo/config.toml`).

```bash
bash scripts/web-build.sh
node scripts/playtest-push.mjs web dist/export/web/<folder> --project <user>/<project>
node scripts/playtest-push.mjs web dist/export/web/<folder> --project <user>/<project> --push

cargo shuyi export windows --release
node scripts/playtest-push.mjs windows dist/export/windows/<folder> --project <user>/<project> --push
```

Without `--push` it is a dry run that says what would happen. `<folder>` is
the one the target's `export-report.json` names, not the zip beside it; the
`.debug` file beside the Windows one is never pushed. `web-build.sh` runs
`cargo shuyi export web --release`: the program and a pack of its files, and
then the game's icon on the page.

### What testers should know

- **On the web** the save is in the browser, on that device: clearing the
  site's data or a private window loses it. **Settings → Export the save**
  makes a copy, and **Import a save** reads it, in the Windows build too.
- **On Windows** the save is in the user's own folder, so a new build finds it.
- **The password guards the page, not the game's own address.** The game runs
  in a frame from `html-classic.itch.zone`, which plays without the password
  for whoever is given that address. A new password doesn't close it.

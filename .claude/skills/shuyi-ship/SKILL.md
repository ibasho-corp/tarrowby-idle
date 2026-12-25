---
name: shuyi-ship
description: Use when building a game for players or the web, adding a target such as the Steam Deck, writing its credits, making store pictures, or before showing it in public. Covers `export`, the web build, targets' controls, a baked pack, credits, the reveal kit, a marked closed build. Not for pre-commit checks (shuyi-gates) or a new game (shuyi-new-game).
license: MIT OR Apache-2.0
metadata:
  version: "1.0"
---

# Ship a game

A game made with `shuyi new` builds for the desktop and the web as it
is. Its `files/` folder is embedded in the binary, so a release build is
one program. Each other target needs a few lines more.
Ship only what `check --target` passes.

## When to use it

- Building the game for players: a release build, or the web.
- Adding a target to the ones it ships on (the Steam Deck, the web).
- Writing the credits of a font, a picture or vendored code.
- Pictures for a store page or a README.
- Before the first public footage: the reveal kit.
- A press, playtest or publisher copy for one person, and finding whose
  copy leaked.

## When not to

- The checks before a push: `shuyi-gates`.
- Controls and key names: `shuyi-input` (this skill only adds a
  target's buttons).
- Starting a game: `shuyi-new-game`.

## Steps

1. **Pass the gates first** (`shuyi-gates`). Give the game its own id
   in `shuyi.ron`'s `app` (`io.github.<you>.<game>` in place of
   `com.example.…`; `created_with` keeps the first one), and its icon
   (`icon`, one square PNG of 512 pixels or more), then run `cargo shuyi app-info`: the player's saves are
   kept under the id, so it never changes after a release, and the
   window's icons are downscaled from the icon, except the sizes
   `icon_sizes` draws by hand (`{ 16: "art/icon-16.png" }`, for art that
   turns to mud when scaled). Then check every target
   `shuyi.ron` lists:

   ```bash
   cargo shuyi check --target all
   ```

   For each target it checks that the frame fits its display at the
   game's scale, the smallest text is tall enough, and every screen's
   required actions fit its buttons, and `app` too. A problem names the
   setting to change (`targets` or `app` in `shuyi.ron`, or the keymap's
   `targets`).

2. **A package per target**, from the game's folder:

   ```bash
   cargo shuyi export windows --release
   ```

   It runs the target's check first (`windows`, `linux` and `macos`
   check the `desktop` profile) and builds nothing on an error. Then it
   writes the package into `dist/export/<target>/`: `windows` a zip,
   `linux` a `tar.gz`, `macos` a folder with one `.app` for Apple
   silicon on macOS 14.2 and later (no Intel Macs), signed ad hoc, `web` the web build's
   folder and its zip (step 3 first), and `playdate` a `.pdx` and its zip
   (`docs/targets/playdate.md`). Each desktop target builds on its
   own system, and a missing Rust target says its `rustup target add`.
   - Every package carries `NOTICES.txt` (step 3), and the `windows`
     and `macos` ones `HOW-TO-OPEN.txt`: the packages aren't signed by a
     developer, so players open them once by hand.
   - `--release` remaps the build's paths and refuses a program that
     still holds one of this machine's. On `windows` and `linux` it
     keeps `<package>.debug` beside the package: keep it for crash
     reports, and never ship it. A release from a tag (step 8) keeps
     each one in the draft `<tag>-debug`.
   - `--release` on `windows`, `linux`, `macos` and `web` ships the game's
     files baked into `<package>.pack` beside the program (in a `.app`, in
     `Contents/Resources`; on the web beside `index.html`), when the
     game's package has a `packed` feature, as a new game's has: the
     export bakes it (step 6), proves it equal to the files, and builds the
     program with `packed`, which reads it in place of embedding them.
     `cargo run` keeps the embedded files. A game of its own shape adds the
     feature, a `GameTools::bake`, and opens
     `shuyi::app::pack_beside_program(env!("CARGO_PKG_NAME"), stamp)` under
     it (Hello, Grid's `layer` does).
   - `export-report.json` beside it gives the version, the sizes, the
     check's warnings and the signing; `--run` runs the package, on its
     own system.
   - Before a desktop package goes out, start it with no window:
     `cargo shuyi try-package dist/export/windows/<package>.zip`, on its own
     system. It loads the real pack, plays 60 frames in memory and prints a
     report; exit code 0 is a pass. `--saves <folder>` gives it an old save
     to read, and `--script <file.ron>` the steps to reach it
     (`(steps: [act("Confirm")])`). It sees no picture and hears no sound.
   - `exposure-report.json` beside it lists what the final package holds:
     each file with its source and SHA-256, each file of each pack, the
     debug file and the features. Before a public demo, add a `disclosure`
     part to `shuyi.ron` (`allowed_files`, `allowed_pack_entries`,
     `forbidden_paths`, `canaries`; each path whole, no patterns): what it
     doesn't allow refuses the export and removes the package. It finds what
     is written plainly, so leave out of the build what mustn't be seen; a
     menu that hides a level doesn't hide its file.
   - A public demo is an edition: `shuyi.ron`'s `editions` (`public-demo`,
     `full`), built with `--edition <name>` on any target. Each names its
     `content` folder (the files its program embeds, handed to the build as
     `SHUYI_CONTENT`), always its `default_features`, its `never_features`
     (refused however Cargo turns one on), its `features`, and its own
     `beside` and `disclosure`. Keep the full game's code behind a feature
     the demo leaves off, its files out of the demo's folder, and a canary
     in each file of what isn't out yet. It goes in
     `dist/export/<edition>/<target>/`, and both reports name the edition.
     On the Playdate the edition's pack, sounds and music are baked from
     its `content` folder by the tool program built with it (`cargo shuyi
     bake --content <folder>`), and the edition says
     `default_features: false`.

   A release build on Windows opens no console window.

3. **The web build.** A new game has the three things it needs (keep
   them, or add them to a game that lacks them):
   - a `web` entry in `shuyi.ron`: the game's package and binary (its
     crate's name), the page's title and the folder it goes in:

     ```ron
     web: (
         package: "moon-garden",
         bin: "moon-garden",
         title: "Moon Garden",
         dist: "dist/web",
     ),
     ```

     `music` and `voice` name folders of `.ogg` tracks and voice clips
     copied beside the page, and `features` the package's features a
     `--<feature>` flag turns on;
   - `crates/game/build.rs`, so the binary links with the page's JS
     plugins (storage, controllers), which the page gives it when it
     runs:

     ```rust
     fn main() {
         let arch = std::env::var("CARGO_CFG_TARGET_ARCH");
         let os = std::env::var("CARGO_CFG_TARGET_OS");
         if arch.as_deref() == Ok("wasm32") && os.as_deref() == Ok("unknown") {
             println!("cargo:rustc-link-arg=--allow-undefined");
         }
     }
     ```

     Never in `.cargo/config.toml`'s `rustflags`: a `RUSTFLAGS` variable
     (CI sets one) replaces those, and the flag is lost.
   - `targets = ["wasm32-unknown-unknown"]` in `rust-toolchain.toml`.
     `cargo shuyi doctor` says whether the web target is installed.

   Then:

   ```bash
   cargo shuyi web --release
   ```

   It writes the page, its loaders and `<bin>.wasm` into `dist/web/`
   (which `.gitignore` leaves out), and prints the folder and the
   binary's size. With `wasm-opt` on `PATH` (Binaryen's) a release
   build is made smaller too; without it the build warns, and a release
   `export web` fails unless `shuyi.ron`'s `export` part says
   `wasm_opt: optional`. Serve the folder over HTTP to play it: a page opened as
   a file doesn't load the binary.

   Beside the page it writes `NOTICES.txt`, which the build owes the
   works in it: the crates compiled in, the page's scripts and the
   game's own license texts, then each license text once. Publish it
   with the page. The game names its own texts (its font's, any bought
   art's) in `shuyi.ron`, each file put in whole; a missing one fails
   the build:

   ```ron
   notices: (texts: ["crates/game/files/font/Terminus-LICENSE.txt"]),
   ```

   A crate whose license text can't be found is still listed, and the
   build prints a warning naming it.

4. **Another target.** Add it to `shuyi.ron`'s `targets`, with its frame
   in pixels, its scale (`integer` or `fit`) and the height of its
   smallest text. A target with no keyboard (the Steam Deck, the
   Playdate) needs its buttons in `files/keymap.ron`'s `targets`, by its
   id, an action to buttons as the `pad` table writes them:

   ```ron
   targets: {
       "steam-deck": {
           "Up": ["DpadUp", "LeftStickUp"],
           "Confirm": ["South"],
           "Cancel": ["East"],
       },
   },
   ```

   Every action a screen requires needs a button, each its own. Run
   `cargo shuyi check --target all` again. The engine's profiles name
   each target's display, buttons and status; a target whose platform
   backend the engine doesn't have yet is checked, never built.

5. **The credits.** Write every third-party work the game uses (a font,
   a picture, vendored code) in a credits file, `files/credits.ron`, and
   read it back:

   ```bash
   cargo shuyi import crates/game/files/credits.ron
   ```

   A game made with `shuyi new` uses one, the Terminus font (its license
   is beside it, in `files/font/`). The worked example's
   [`credits.ron`](example/credits.ron) credits it. Music and sound
   effects are credited in the game's audio manifest instead. A credits
   screen of the game's own reads the file (`shuyi::assets::credits`:
   `merge` makes one list of the file and the audio manifest).

6. **A pack**, if the game ships its files baked into one (`.shuyipak`):
   its tools give `GameTools::bake`, and

   ```bash
   cargo shuyi bake --target web --out dist/game.shuyipak
   cargo shuyi check --baked
   ```

   say what went in and prove the pack equal to its sources;
   `bake --out <file> --check` proves a pack file already made. A game made
   with `shuyi new` bakes its English, palette and font atlas
   (`BasicTools::bake`), and a release export bakes it for you (step 2).
   On the web the pack arrives while the game runs: a `BasicGame` waits for
   all of it, and a game with its own load (`Start::in_steps`) polls
   `shuyi::platform::Arrivals` before it reads, or a late file is an error.
   For a black-and-white target, its tools bake every picture
   as a one-bit picture (`Bake::under_as("", OneBitFile)`) from the
   bundle `Bundle::for_target` lays out, its `assets@<target>/` folder
   over `assets/`. `cargo shuyi bake --target playdate --sheet sheet.png`
   names the pictures dithered (their `onebit` settings in a `.meta`
   beside each, or a folder's `_folder.meta`) and draws each beside its
   source: one the dither spoils is drawn by hand at the same path in
   `assets@playdate/`.

7. **Pictures for a store page** come from the game with no window:

   ```bash
   cargo shuyi frame-png shot.png --keys "Enter" --scale 3
   ```

   An animated picture of the game moving, for a README or a store
   page, is an APNG that loops forever:

   ```bash
   cargo shuyi frame-png moving.png --keys "Enter" --every 0.05 --count 40 --apng
   ```

   To keep the README's own picture current, write those arguments
   (after the file's name) in a `preview` part of `shuyi.ron`:

   ```ron
   preview: (args: ["--keys", "Enter", "--every", "0.05", "--count", "40", "--apng"]),
   ```

   `cargo shuyi frame-png --preview` then writes `preview.png` at the
   project's root, at most 512 KiB, and a test that calls
   `shuyi_cli::frame_png::preview::check(&project, &tools)` fails when
   the game shows something else, naming the frame and the command that
   remakes it.

   Still pictures for the game's docs are kept the same way, each named
   in a `shots` part (a name is lowercase letters, digits and `-`):

   ```ron
   shots: {
       "title": (args: ["--scale", "1"]),
       "playdate": (args: ["--keys", "Enter", "--scale", "1", "--target", "playdate"]),
   },
   ```

   `cargo shuyi frame-png --shots` writes each to `shots/<name>.png`, at
   most 256 KiB (`--shot <name>` writes one), and a test that calls
   `shuyi_cli::frame_png::kept::check_shots(&project, &tools)` fails on a
   stale one, naming its first pixel that differs, and on a file in
   `shots/` that no shot names: keep nothing else there.

   Where only a GIF is taken (a forum, a chat, an older store page),
   `--gif` writes the same frames as a GIF that loops forever. Its
   colours are exact, never dithered: a frame of more than 256 colours
   is refused, and the APNG is the answer then.

   The store pages themselves, their text and their prices are the
   game's owner's.

8. **A release from a tag.** The game's `.github/workflows/release.yml`
   builds every package CI can on its own system, then makes a GitHub
   Release of the tag with them and `SHA256SUMS`: a **draft**, which only
   people who can change the game see, unless the owner set the
   repository variable `PUBLISH_ON_GITHUB` to `true` (a free download for
   anyone; a private repository's release is published, and private).
   The debug files go in a draft of their own, `<tag>-debug`, which
   nothing publishes (`gh release download <tag>-debug`). A public
   repository's packages with the private files pass between its jobs
   sealed with `PRIVATE_ASSETS_KEY`, never as plain artifacts. First see
   what it builds, and that the tag names the version:

   ```bash
   cargo shuyi export --plan --tag v0.1.0
   ```

   The version is `shuyi.ron`'s `app.version`, else the workspace's in
   `Cargo.toml`; after changing it, run `cargo shuyi app-info` and
   commit. A target no exporter builds (the Steam Deck, today) is a
   limit, not an error; `playdate` is `check-only`, since its SDK can't
   be downloaded in CI: export it on a machine with the SDK. Then tag,
   with the notes as the tag's message, and push the tag:

   ```bash
   git tag -a v0.1.0 -m "The first release"
   git push origin v0.1.0
   ```

   Ask the game's owner before pushing a tag: it can publish the game
   (itch.io, `PUBLISH_ON_GITHUB`). Where it publishes is the owner's
   choice, each place an option they turn on; by default, nowhere. A
   dry run, the Release workflow run from the repository's Actions tab,
   builds the packages and publishes nothing. itch.io is the owner's to
   turn on: the repository variable `ITCH_GAME` (`user/game`) and the
   secret `BUTLER_API_KEY`; then each release but a prerelease
   (`1.2.0-beta.1`) is pushed to a channel per target, and the owner sets
   the `web` channel to play in the browser once, on itch.io. The macOS
   app has no Developer ID signature, so players open it from System
   Settings, Privacy & Security.

9. **Before the reveal**, the first public footage of the game: a
   gameplay idea can be copied from footage alone, and nothing stops
   that, so keep the evidence of what is the game's, and when. List the
   approved captures and the store page in a `reveal` part of
   `shuyi.ron`:

   ```ron
   reveal: (
       store_url: "https://store.steampowered.com/app/123/Moon_Garden/",
       keywords: ["moon", "garden"],
       captures: [
           (file: "preview.png", what: "the walk to the well",
            encodes: ["shots/preview-steam.webp"]),
       ],
       sums: "release/SHA256SUMS",
       receipts: ["release/moon-garden-windows.zip.sigstore.json"],
       salts: "private/reveal-salts.ron",
   ),
   ```

   `name` is `app`'s unless it says; `encodes` are the same capture as a
   platform re-encoded it; `artifacts` (a demo's package) are recorded by
   hash, never copied, and a store page alone needs none; `sums` is a
   release's `SHA256SUMS` (step 8) and `receipts` its attestations or any
   dated receipt. Then:

   ```bash
   cargo shuyi reveal prepare
   cargo shuyi reveal verify dist/reveal
   ```

   `prepare` writes the kit into `dist/reveal` (`out` to change it):
   every file copied whole, `reveal.ron` with each one's SHA-256, and the
   kit's digest, the manifest's own SHA-256, in `reveal.ron.sha256`.
   `verify` checks a copy anywhere, with no project (`--digest <digest>`:
   against the one published). Work through `CHECKLIST.md` before the
   footage goes out:
   - open the store page and check its name and media are the approved
     captures;
   - publish the digest where it is dated: a pushed commit or tag, a
     release's notes (the kit's own date is the machine's clock);
   - copyright registration of the art, music and text: in the US about
     US$65, and statutory damages need it before the infringement or
     within three months of first publication (17 U.S.C. 412). Whether
     to register is the game's owner's call; the kit only reminds, and is
     not legal advice.

   To prove later what isn't shown yet (a design note, a level),
   `cargo shuyi reveal commit <file>` keeps a salted commitment in the
   `salts` file, whose digest the next `prepare` records; `cargo shuyi
   reveal open <file>` shows the file opens it. Keep the salts file
   private, and back it up: in the private files' checkout (`private/`)
   but outside its `files/`, which the build embeds, and never in a
   public repository. Without it nothing opens. `EVIDENCE.md` lists every hash, and ends with what a
   report of a copied clip fills in. The kit judges nothing and sends
   nothing.

10. **A closed build's copy for one recipient** (press, playtest,
    publisher). The limit first: a mark is circumstantial evidence,
    never proof. Two recipients who compare their copies find and remove
    every mark, a repacked pack loses its mark, a picture saved again at
    a lower quality loses its, and an overwritten program field loses
    its. Say so whenever a match is reported. With the kit prepared
    (step 9), name a picture of the game's with at least seven colors,
    never its text, by its path in the pack:

    ```ron
    export: (overlay_picture: "tiles.png"),
    ```

    ```bash
    cargo shuyi export windows --release --recipient press-jane --label "Jane, Example Magazine" --signing-key <ssh private key>
    ```

    The package is made as for a release, then copied into
    `dist/recipients/<id>/<target>`. The copy's program, pack and that
    picture each hold the recipient's 8-character code. The copy passes
    the disclosure check, and `dist/recipients.ron`, beside the kit, gets
    an entry signed with the key (`recipients.ron.sig`, `ssh-keygen -Y
    sign`). Keep the key outside the repository; `SHUYI_SIGNING_KEY`
    names it in place of the flag. Desktop and web only, release and
    packed builds only. `shuyi::app::recipient()` gives the code in a
    copy and `None` in the public build, for a faint corner line the game
    may draw. A copy that turns up:

    ```bash
    cargo shuyi export --detect-recipient <package, folder, program, pack or png>
    ```

    It answers each mark found, the code it holds, and whom the ledger
    gave it. On the public build it says "no mark found". Pair each copy
    with a store key of the recipient's own: the key names the account
    that played, which no mark in a file can.

## Licenses

Every work the game ships, code or not, must be under a license that
lets it be shipped. A credit's `license` is one of the engine's list
(`shuyi::assets::credits::LICENSES`: MIT, Apache-2.0, the BSD licenses,
CC0, the OFL and the like), or `Custom (<seller>)` for a bought work,
which names the files it covers. A credit the check refuses is never
made to pass by changing its license or by adding a license to the list:
whether the game may use a work is its owner's call. Ask the owner, or
take the work out.

## When it fails

Branch on the answer's `code`, never its message, and read its page
with `cargo shuyi explain <code>`:

- `check --target` answers `ok: false` with no code: each target's
  `problems` has its `check` (`fits`, `text`, `controls`, `one-bit`,
  `app`),
  its `setting` and its message. Change that setting; a `warning` doesn't
  fail it.
- `SH3003`: no such target in `shuyi.ron`'s `targets`, or the target
  profiles don't load. The message lists the ids there are.
- `SH1002`: `shuyi.ron` has no `web` entry, or lacks another part a
  command needs.
- `SH3001`: the game's tools don't offer the operation (`bake` with no
  `GameTools::bake`).
- `export`: `SH3008`, the target's check found errors (listed); `SH3009`,
  the program holds a path of this machine (code writes one in as a
  value, such as `env!("CARGO_MANIFEST_DIR")`); `SH3010`, no exporter or
  no run step for that target yet; `SH3011`, the build or a packaging
  tool failed; `SH3012`, the package holds what the `disclosure` part
  doesn't allow (each file named, with its source); `SH1003`, a Rust target
  or tool is missing.
- `export --recipient`: `SH1002`, refused before anything is built: no
  `--release`, no `packed` feature, a target with no overlay, no
  `export.overlay_picture`, an id that isn't plain, no signing key, a
  kit that doesn't verify, or a picture with too few colors. `SH1003`,
  `ssh-keygen` is missing, or a macOS copy wasn't signed again on macOS.
- `export --plan --tag`: `SH0001`, the tag isn't `v` and the version
  (both named): tag the version the game has, or set the version and tag
  that commit.
- `reveal verify`: `SH3015`, the kit isn't as it was sealed; each problem
  names a file (changed, missing, or not in the manifest). Copy the kit
  again from a copy that verifies, never edit it; captures that really
  changed are a new kit (`reveal prepare`), with a new digest.
- `import` answers `ok: false` with each error's file and line (and its
  code when its class has one): a credit with an empty field, a source
  that isn't a web link, a license not on the list.

## Worked example

[`example.ron`](example.ron) runs on a new `grid` game: its own id and
`app-info`, then `check --target all` passes; the Steam Deck added to its targets fails it, with the
controls' problem; a button table in the keymap fixes it. Then the web
build as the game has it, `cargo shuyi web --release`, the
page and the binary in `dist/web/`, a credits file that `import` reads,
the release's plan (the Steam Deck a limit, a wrong tag refused), and
the gates still passing.

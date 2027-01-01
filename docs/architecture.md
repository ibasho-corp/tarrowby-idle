# THE architecture

Title ("Tarrowby Idle"): held in **one variable**, `shuyi.ron` `app.name` (written into
`app_info::APP.name` by `cargo shuyi app-info`). This document says "the game".
No Rust, RON text or test in `crates/rules` names it, and player text writes
`{game}`.

Synthesis of three proposals the agent wrote and judged (a simulation-first
spine for `crates/rules`, a UI-first spine for `crates/game`, a data-first
content model), with the judge's fixes applied. Those working notes, and the
`research/*.md` notes named below (engine gaps, engine ticket proposals P1-P22,
art, the source MMO's facts), are the agent's research, not files of this
repository (facts about the source MMO belong in the private repository,
ADR-0002). Engine: 0.1.0, from crates.io. Every
engine type named here was checked against the engine's source at that version. Skill ids,
pages and characteristic labels come from [`design/roster.md`](design/roster.md).

Ticket numbers: the plan's ids `T01`-`T17` (milestone M1) are filed as the
tickets named here (`tickets/open/`); `T18`-`T52` (M2, M3) are not filed yet and
keep their plan ids ([`plan/build-plan.md`](plan/build-plan.md)). Design questions
`D01`-`D08` are tickets 0002-0009.

Numbers marked `[tune]` are stand-ins the bots tune; `[verify]` are remembered
Wurm facts to check on Wurmpedia; `[D0x]` is a default that a design ticket for
Nick may change ([`plan/build-plan.md`](plan/build-plan.md) §1).

---

## 0. The decisions in one screen

| # | Decision |
|---|---|
| 1 | **Two crates.** `crates/rules` (package `tarrowby-idle-rules`, lib `rules`): pure, fenced, holds units, content schema + validation, state, commands, the action engine, saves' shape, bots. `crates/game`: files, Shell screen, views, skins, the wall clock, storage, tools. Non-shipped tools are `crates/game/examples/*.rs` (`tools` feature). |
| 2 | **Rules on the turn path.** `Sim { content: Arc<Content>, world: World }` implements `shuyi_core::turn::TurnRules`. The state changes only through `Command`s. Time is a command. |
| 3 | **Time unit: engine steps** (60/s). `World.now: Steps(u64)`; per-clock `u32` (`Countdown`, `Every`). Content writes durations as text (`"6s"`, `"12h"`), converted once at load (rounded up, as `steps_from_ms`). |
| 4 | **One time path.** Live: `Advance { steps }` per frame. Missed or offline: `Away { seconds }` (rules cap it, bank the excess as Rested) then `CatchUp { steps }` slices. All go through one event-to-event `advance_by`. Law: any split of the same span gives the same `state_hash`, and away equals live up to the cap. |
| 5 | **No per-step drift and no batch luck.** Every completion, swing and tick is simulated and rolls its own fixed number of draws. 24 h of the fastest action is ~50k events, sliced over frames behind a progress card. |
| 6 | **Decimal fixed-point units**: `Pts` (skill, 1e-6), `Ql` (1e-4), `Power`, `Chance` (ppb), `Mult` (1e-4), `Steps`, `Grams`, `Worth` (hundredths of a copper: what a thing is worth), `Coins` (whole copper: what is paid; ADR-0018). Content writes decimals as text (`"23.5"`, `"62%"`); a RON float is a load error. No float in the rules. |
| 7 | **Content is data.** Every `.ron` under `files/content/` has one shape, `Pack` (all lists optional), merged in path order; material templates (`{m}`); every problem reported with file and line. Rules hold **dense `u16` ids**; content, text keys and saves hold **string ids**. |
| 8 | **Luck**: five `SimRng` streams (`work`, `rarity`, `loot`, `combat`, `world`) in the state; each event kind draws a **fixed count** of raw `next_u32`s, compared in parts per billion. |
| 9 | **Bank**: one stack per `(item, rarity, tier)`, its units by quality band, each band with `count` and `ql_sum` (exact average, no drift); tools, gear and corpses are **instances**. |
| 10 | **One modifier fold** (`Mods`) for every bonus (characteristics, gear, rarity, enchants, buffs, stations, tracks, familiarity), with `why()` for the "why is my number this" tooltip. |
| 11 | **Saves**: a string-keyed `SaveFile` RON envelope (`version`, `made`, wall times, hash, `WorldDto`, orphans); migrations are `ron::Value -> ron::Value` steps; renames are content data. Storage keys `save_auto`, `save_prev`, `save_head` per engine profile. |
| 12 | **Wall time** is read in one game file, `clock.rs`, with `miniquad::date::now()` (native and web), installed at run time by the binary only; tools and the Harness have no clock, so they stay exact. |
| 13 | **One root `Shell` screen** owns the `Session` (the live `Sim`). Modals, popups, tooltips and toasts are drawn inside it, so the simulation never stops under a dialog (engine 2367 is parked). `Own = Arc<Content>`; a hot reload re-maps the world through the save DTO. |
| 14 | **Console 1280×720 logical px at 8×16 cells**: `CONSOLE = ConsoleSpec::text(160, 45)`, Terminus 16, `scale: fit`: the picture fills the window, and the player can ask for whole pixels in Settings (0640). This is the fallback 0401 took; 960×540 at 6×12 cells (Terminus 12) waits for ticket 0003's answer and its font. |
| 15 | **Graphics are a skin.** Pages build plain views (`Serialize + JsonSchema + PartialEq`); every screen paints with `skin::of(&ctx.game)` (0503): `PictureSkin` wraps `GlyphSkin` and swaps sprites from the private `skin/icons.ron`, falling back to glyphs per icon. |
| 16 | **Mouse only** (Nick, ticket 0010; [ADR-0011](adr/0011-mouse-only-no-keyboard-shortcuts.md)). Painters record a hit for everything; pages read `input.pointer()` only (click, hover, right button, wheel); a header Menu button replaces Cancel and opens the game's own menu ([ADR-0012](adr/0012-the-menu-button-opens-the-games-own-menu.md)); the `ActionSet` is the six `UiAction`s the engine requires, nothing more; no focus, no help row naming keys. *Superseded 2026-12-20:* "Mouse first, every click has a key path. Long-form `ActionSet`; focus regions; right-click is an action bound to `MouseRight`." |
| 17 | **Parallel build by stubs.** Ticket 0201 declares every module file, every `Command`/`Event` sub-enum, every `World` part, every `Pack` kind and every time hook as compiling stubs. Later tickets edit only their own files. |

---

## 1. Crates, workspace and the fence

### 1.1 Workspace changes (`Cargo.toml`)

```toml
[workspace.dependencies]
# existing: shuyi, shuyi-cli, shuyi-app, shuyi-assets (the same exact version)
shuyi-core = "=0.1.0"
serde = { version = "1", features = ["derive"] }
ron = "0.12"
schemars = { version = "1", default-features = false, features = ["derive"] }
proptest = "1"
# exactly the version Cargo.lock already holds, for clock.rs only (not macroquad:
# cargo-deny reports its soundness advisory RUSTSEC-2025-0035 for a direct dependency)
miniquad = { version = "=<as in Cargo.lock>", default-features = false }
```

### 1.2 `crates/rules/Cargo.toml`

```toml
[package]
name = "tarrowby-idle-rules"      # not player text; the title lives in shuyi.ron
[lib]
name = "rules"
[features]
schema = ["dep:schemars", "shuyi-core/schema"]
cheats = []                      # Command::Cheat, for tests, play.ron and tools only
[dependencies]
shuyi-core.workspace = true      # TurnRules, SimRng, Countdown, Every, state_hash, SaveFormat, Made, bots
shuyi-assets.workspace = true    # parse_ron, ContentError, line_of (bytes in, no I/O)
serde.workspace = true
ron.workspace = true             # save text and ron::Value migrations
schemars = { workspace = true, optional = true }
[dev-dependencies]
proptest.workspace = true
```

Never `shuyi`, `shuyi-ui`, `shuyi-app`, `macroquad`, `rand` (the layers test fails).

### 1.3 The fence (copied by hand until engine 3746)

- `crates/rules/clippy.toml`: verbatim from
  `templates/shuyi-default/stages/top-down-grid/crates/rules/clippy.toml`
  (bans `HashMap`, `HashSet`, `f32`, `f64`, clocks, env, threads, fs, `rand`).
- `crates/rules/tests/layers.rs`: verbatim (no screen, device or tool crate under the rules).
- `crates/rules/AGENTS.md`: the template's, with the grid wording replaced by this file's §7-§14.
- `shuyi.ron`: `rules: "tarrowby-idle-rules"`; `check_keys.rust` adds `crates/rules/src`;
  `check_text` as the grid stage's (`dir: "crates/game/src"`, `max_literals: 0`).
- In the rules: `usize` never appears in a saved or hashed type; every `Vec` indexed by a dense
  id is sized from `Content` at construction.

### 1.4 `crates/game` additions

- deps: `rules = { package = "tarrowby-idle-rules", path = "../rules" }`, `miniquad` (clock only),
  `serde`, `ron`, `schemars`; `tools` turns on `rules/schema` and `rules/cheats`.
- `main.rs` calls `game::run()` (which installs the wall clock, §16.2) instead of `run_game(game())`.

---

## 2. File tree and responsibilities

### 2.1 `crates/rules/src`

| File | Responsibility | Owner ticket |
|---|---|---|
| `lib.rs` | module list, re-exports (`Sim`, `Command`, `Event`, `Refusal`, `Content`, units, ids) | 0201 |
| `units/mod.rs` | `Pts`, `Ql`, `Power`, `Chance`, `Mult`, `Steps`, `Grams`, `Worth`, `Coins`; `mul_div`, `apply_mults` | 0202, 0719 (`Worth`) |
| `units/dec.rs` | `Scaled` trait, `Dec<T>` serde (text and whole numbers, never floats), `parse_scaled`, `parse_duration`, `parse_weight`, `parse_chance`; a `Worth` is written `"0.15c"` or `"15%c"` | 0202, 0719 |
| `units/curve.rs` | `Curve<X, Y>`: sorted points, linear between, flat outside, one floor (i128) | 0202 |
| `luck.rs` | `Rngs` (5 streams), `Draws<const N>`, `draws`, `ppb_hit`, `span`, `pick_weighted` (fixed-count helpers), frozen-draw goldens | 0202 |
| `ids.rs` | dense id newtypes, `InstanceId`, `Names<I>`, `Table<I, T>` | 0203 |
| `content/mod.rs` | `Content` (built, immutable), `ContentFile`, `Content::build` | 0203 |
| `content/pack.rs` | `Pack`: the raw shape of every file (each kind an `Option<Vec<Raw…>>`) | 0201 (stub), 0203 |
| `content/expand.rs` | `{m}` / `{m.var}` / `{M}` template expansion over materials, for rows and text | 0203 |
| `content/pantry.rs` | which items the pantry keeps: `Content::in_pantry`, worked out when the content is built | 0217 |
| `content/validate.rs` | cross-kind checks (refs, cycles, reachability, text keys, ranges) → `Vec<ContentError>` | 0203, grown by kind tickets |
| `content/kinds/{skill,char,page,material,item,action,improve,loot,creature,area,shop,project,track,crop,animal,recipe,tuning}.rs` | per kind: `Raw…` (serde), built `…Def`, `resolve()` raw → built | stub 0201; each kind's system ticket |
| `content/fixtures.rs` | `fixtures::tiny() -> Arc<Content>` built in code (2 skills, 6 items, 4 actions, 1 creature): rules tests never read files | 0203 (grown by system tickets, append-only) |
| `state/mod.rs` | `World` (saved, hashed), `PlaySettings`, `Stats` | 0201 (stub fields), 0204 |
| `state/bank.rs` | `Bank`, `StackKey`, `Stack`, `Instance`, `Rarity`, take/put rules | 0204 |
| `state/activity.rs` | `Activity`, `Work`, `Until`, `ImproveStep` | 0204, 0220 |
| `command.rs` | `Command` (top level, all variants declared in 0201) | 0201 |
| `event.rs` | `Event`, `StopReason`, `Sink`, `VecSink` | 0201, 0204 |
| `refusal.rs` | `Refusal` | 0201 |
| `sim.rs` | `Sim`, `Sim::new`, `TurnRules for Sim` (dispatch to systems), `Sim::hash` | 0204 |
| `time.rs` | `Hooks`, `ORDER`, `advance_by` (the only loop that moves time) | 0204 |
| `work/mod.rs` | the activity system: `HOOKS`, `start`, `stop`, `complete` (one completion, fixed order) | 0205 |
| `work/ware.rs` | the ware an action names (`ActionDef.ware`): which one is used and what it adds; loads (`projects.rs`) ask it a unit at a time | 0690, 0710 |
| `work/plan.rs` | `Plan`, `Sim::plan` (pure; the UI's numbers and the rules' numbers are the same code) | 0205 |
| `work/check.rs`, `gain.rs`, `quality.rs`, `tools.rs`, `familiarity.rs` | the formulas of §9 | 0205 |
| `mods.rs` | `Mods`, `Target`, `Sel`, `Op`, `Source`, `Mods::of`, `value`, `mult`, `blocks`, `why` | T18 (stub returns identity in 0201) |
| `away.rs` | `AwayRun`, `AwayReport` (a `Sink`), `Away`/`CatchUp` handling | 0206 |
| `bank_cmd.rs` | `BankCmd` (`Sell`, `SellBelow`, `Bundle`, `BundleOf`, `SellBundles`, `BreakUp`, `Lock`, `Split`), coins | 0210 (split from 0406), 0719 |
| `trade.rs` | what goods bring sold together, what is cheap (`cheap`), how many go in a bundle (`Goods::bundle`) | 0719 |
| `bundle.rs` | what a stack or single things can be bundled into (`offer`, of one quality band `offer_of`), making, selling and breaking up | 0719 |
| `state/bundles.rs` | the bundles in the bank: piles of one size, with their units, by stack key | 0719 |
| `shop.rs` | `ShopCmd` (`Buy`), upgrades (bank slots), packs of what costs less than a copper | 0210 (split from 0406), 0719 |
| `in_use.rs` | `InUse`: whether a thing is in use, for what, and what is used in its place; `Event::TookOver` | 0651 |
| `gear.rs` | `GearCmd` (`Wear`, `TakeOff`), slots, armour, sets, two hands | 0205 (tools), 0219 (hands), T24 (armour) |
| `gear/metal.rs` | what a tool's metal gives (`MaterialDef.tool`): `tool_mods`, `more_ql`, `wear_every`, `second`, `helps`, `tool_rank` | 0663 |
| `gear/pick.rs` | which tool is used: `best_tool`, the player's `ToolPicks` | 0664 |
| `improve.rs` | upgrading: back to the best first, a pass's steps, the limit, keeping gear up as the character works, `forecast` | 0220, 0231 |
| `veins.rs`, `caskets.rs` | the rock face, its veins and searches; treasure caskets and trails | 0385 to 0389 |
| `body.rs` | `Body`, `BodyCmd` (`Eat`, `SetLarder`), wounds healing, the meal; `HOOKS` | 0208 (wounds/heal), T25 (food) |
| `buffs.rs` | `Buff`, `BuffKey`, timed buffs, Rested drain; `HOOKS` | T41 |
| `rarity.rs`, `rarity/` | the wait for a lucky moment, tiers, what they give, using rare material; `HOOKS` | 0232-0234 |
| `queue.rs` | `QueueCmd`, work orders | T42 |
| `loot.rs` | a loot table's rolls into the bank: a kill's drops, and what work finds (an action's `extra`) | 0208, 0304 |
| `combat/{mod,swing,spawn}.rs` | `Fight`, `FightCmd`, swings as checks, wounds, kills, prefixes | 0208, T24 |
| `projects.rs` | projects, stations, loads, `ProjectCmd`; `HOOKS` | 0309 |
| `allow.rs` | what may be used where any of a kind will do | 0660 |
| `fires.rs` | which station serves work and what it gives there; fires and fuel | 0336 |
| `farm/{mod,jobs,rotation,seasons,save}.rs` | plots, `FarmCmd`; the jobs of a round; what follows what and the soil; the year; the save; `HOOKS` | T21 |
| `ranch/` | pens, animals, breeding, coats and their sets, sales, the rounds, taming, the beast beside the character; `RanchCmd`; `HOOKS` | 0355, 0356, 0631, 0633 |
| `tracks.rs` | deity, priesthood, meditation paths, `TrackCmd`; daily limits; `HOOKS` | T23 |
| `kitchen.rs` | recipe discovery, cookbook, talents; `KitchenCmd` | T44 |
| `settings.rs` | `SettingCmd` (toggles the rules read) | 0204 |
| `cheat.rs` | `CheatCmd` (`cfg(feature = "cheats")`) | 0204 |
| `save/mod.rs` | `SaveFile`, `to_text`, `from_text`, `LoadNotes`, `SaveError` | 0207 |
| `save/dto.rs` | `WorldDto` and the per-part DTOs (string ids) | 0207 (each system ticket adds its part's DTO in its own file as `to_dto/from_dto`) |
| `save/migrate.rs` | `migrate(version, ron::Value)` chain | 0207 |
| `bots.rs` | personas and measures (feature `bots` of shuyi-core is on by default) | 0601, T50 |

### 2.2 `crates/game/src`

| File | Responsibility | Owner |
|---|---|---|
| `lib.rs` | scaffold + `CONSOLE`, module list, `run()` installs the clock | 0401 |
| `main.rs`, `app_info.rs` | scaffold (main calls `game::run()`) | 0401 |
| `title.rs` | scaffold's title + Continue / New game rows | 0402 |
| `stages.rs` | `Action` (re-export of `actions::Action`), `Own = Arc<Content>`, `own()`, `start()` → `Shell`, `tools()` with `with_scene` | 0203 (own), 0403 (start, scene) |
| `content_files.rs` | read every `content/**/*.ron` from the `Bundle` (bytes → UTF-8), hand them to `Content::build`, map errors | 0203 |
| `clock.rs` | `WallClock`, `MiniquadClock`, `FixedClock`; `install`, `now_ms()` | 0402 |
| `session/mod.rs` | `Session`: the live `Sim`, `frame()`, `apply()`, owed wall time, catch-up driving, held ticks, autosave timer | 0402 |
| `session/pack.rs` | `pack`, `unpack`: a save's text as it is stored (ADR-0020) | 0723 |
| `session/saves.rs` | storage keys, write with rotation, load, export/import through player files | 0402 |
| `session/ring.rs` | `RecentLog`: checkpoint + commands since, merged `Advance`s; crash record | 0402 |
| `session/system.rs` | the `on_system` hook (save on Suspend/Quit/LowBattery, note wall time) | 0402 |
| `fmt.rs` | numbers (`1.2K`), skill (`43.271654`), QL (`71.38`), chance (`62%`), coins (`1g 20s 5c`), durations (`1h 05m`, `6.0s`) with suffixes from text keys | 0401 |
| `pointing.rs` | `Gate`: what the pointer may do right after something else came on screen (ADR-0017); `cursor` | 0641 |
| `shell/mod.rs` | `Shell: Screen<Data>`; owns `Session`, `UiState`, last `ShellView`, the skin | 0403 |
| `shell/layout.rs` | `Region`, `Size`, `ShellLayout::of(&GlyphBuffer)` (integer rows/columns; replaced by engine 2329 later) | 0401 |
| `shell/state.rs` | `UiState`: page, tab per page, hover, scrolls, selection, modal, toasts, floaters, log | 0403 |
| `shell/intent.rs` | `Intent`, routing of intents to commands, page changes, modals | 0403 |
| ~~`shell/focus.rs`~~ | *Superseded 2026-12-20 (ADR-0011): no keyboard focus; the file is not written (0408 removes it if merged)* | — |
| `shell/toasts.rs` | toast queue (merge, age by ticks, two shown and the rest waiting: 0512), floaters | 0405 |
| `shell/modal.rs` | modal views and input: Confirm, Quantity, CatchingUp, Away, ItemMenu, StorageFull | 0405 |
| `shell/tooltip.rs` | hover tooltips from `pointer.over` with `Mods::why` breakdowns | T43 |
| `view/mod.rs` | `ShellView`, `PageView`, `IconRef`, chips (`StackChip`, `ToolChip`), `Level`, `ButtonView` | 0403 |
| `view/{header,sidebar}.rs` | header + active strip; sidebar from `Content.groups/pages` | 0403 |
| `pages/<page>.rs` | one file per page body kind: view struct, `build(&Sim, &UiState, &Text) -> View`, `input(&View, &mut UiState, &FrameInput) -> Vec<Intent>` | each page ticket |
| `skin/mod.rs` | `Skin` trait, `Ink` roles, `Look`, the list of the kit's primitives | 0401, 0504 |
| `skin/kit.rs`, `letters.rs`, `motion.rs`, `space.rs` | `Kit`: every primitive a painter draws with, in pixels (ADR-0013, `design/look.md`) | 0504 |
| `skin/ground.rs` | `Ground`: what stands still on a frame, painted once in tiles (ADR-0016) | 0535 |
| `skin/art.rs` | `Art`: the look's own pieces and scenes from the private `skin/kit.ron` | 0504 |
| `skin/glyph/mod.rs` | `GlyphSkin` primitives: frames, bars (pixel `Overlay`), pips, icon from `skin/glyphs.ron` | 0401 |
| `skin/glyph/<page>.rs` | the glyph painter of each page (records hits) | each page ticket |
| `skin/picture.rs` | `PictureSkin`: sprites by icon id from `skin/icons.ron`, nine-slice frames, glyph fallback | 0501 |
| `text.rs` | `Text`: `ctx.text` for UI keys + `Content.text` for content keys, `{game}` filled from `APP.name` | 0203 |

`crates/game/examples/`: `tools.rs` (scaffold), `balance.rs` (bots runner, 0601), `import.rs`
(CSV/TSV → RON drafts into `private/files/content/`, T26).

`crates/game/files/`: `en.ron`, `keymap.ron`, `palette.ron`, `font/` (Terminus 16 atlas),
`audio.ron`, `tunes.ron`, `sfx/`, `content/**` (the tuning, tree, shops, materials and creatures the
game plays with; most items, actions and texts are private), `skin/glyphs.ron`, `skin/icons.ron`
(empty public; real one private).

`crates/game/tests/`: `it/*.rs` pointer tests through the Harness, `demo.rs` (the slice from
end to end), `upgrade.rs`, `views/*.ron` and `looks/` goldens.

---

## 3. The parallel-build discipline

- **0201 declares, later tickets fill.** 0201 creates every file in §2.1 with its public types as
  stubs that compile: each system file has `pub enum XCmd {}` (uninhabited until filled), its state
  struct `#[derive(Default, …)] pub struct X {}`, `pub(crate) const HOOKS: Hooks = Hooks::IDLE`, its
  `Raw…`/`…Def` kinds as empty structs, and `fn apply(sim, cmd, sink) -> Result<(), Refusal>`
  returning `Err(Refusal::NotYet)`. `Command`, `Event`, `World`, `Pack`, `Tuning` and `ORDER` list
  every part from day one.
- **Ownership.** A system ticket edits its own `src/<system>.rs` (+ its `content/kinds/<kind>.rs`,
  its `pages/<page>.rs`, `skin/glyph/<page>.rs`, its public content files, its tests). Adding a
  field to its own state struct or a variant to its own sub-enum touches nobody else.
- **The few shared files** (append-only, one line each, merge in ticket order): `content/fixtures.rs`,
  `content/validate.rs` (a call to the kind's `validate`), `files/en.ron` (UI keys, one section per
  page), `play.ron` (one scenario block per ticket), `shell/intent.rs` (page routing table).
- **Content tickets** own `files/content/<area>/*.ron` (public) or the same paths in the private
  repository, and never edit Rust.

---

## 4. The time model

### 4.1 Units of time

| Where | Unit |
|---|---|
| Content | text: `"250ms"`, `"6s"`, `"2.5s"`, `"45m"`, `"12h"`, `"3d"` → steps, rounded up |
| Rules | `Steps(u64)` for totals (`World.now`), `u32` per clock and per `Advance`/`CatchUp` |
| UI | formatted from steps by `fmt.rs` |

A game day is `DAY = 86_400 * 60` steps of **simulated** time (prayer limits, crop growth,
meditation cooldowns), so it holds offline and the system clock can't move it.

### 4.2 Commands that move time

```rust
Command::Advance { steps: u32 }   // live play: FrameInput::ticks() plus credited owed steps
Command::Away { seconds: u64 }    // time the game did not run; refused while a run is open
Command::CatchUp { steps: u32 }   // simulates up to `steps` of the open run
```

- `Away`: `credited = min(seconds, cap_s)` where `cap_s = Mods::value(OfflineCap, tuning.offline_cap)`
  [D01: 12 h]; `beyond = seconds - credited`; if the player owns a bed station, Rested gains
  `beyond / tuning.rested.per_away` capped at `tuning.rested.cap` [8 h, 0224]. Opens
  `world.away = Some(AwayRun { total, left, beyond_cap, report })`. Simulates nothing itself.
- `CatchUp`: `advance_by(min(steps, left), &mut run.report)`; when `left == 0`, clears the run and
  emits `Event::AwayOver(report)`.
- While a run is open, `Advance` and every player command are refused with `Refusal::CatchingUp`
  (the game holds them, §16.3), so live frames never interleave with away slices.

### 4.3 Where the seconds come from (game side, §16.2)

| When | Credit |
|---|---|
| A save loads | `now_ms - saved_at_ms` (clock going back → 0; back by more than ten minutes, it was put right, and time counts from now) → `Away` |
| Each frame | `owed_ms += (now_ms - last_ms) - ticks*1000/60` (saturating). Whole seconds of `owed` below 60 s become extra steps in this frame's `Advance`; 60 s or more becomes an `Away` |
| Resume, a hidden tab, a laptop asleep, a dragged window, a pushed engine screen (Options, Keys, Pause) | all fall out of the per-frame rule above: the next frame sees the gap |

Tools, `play.ron` and the Harness run with no clock (`now_ms() == None`): only `ticks()` moves
time, exactly as the engine expects. The cheat channel `cheat_away_1h` sends `Away { 3600 }`.

### 4.4 `advance_by`: event to event

```rust
// rules/src/time.rs
#[derive(Clone, Copy)]
pub(crate) struct Hooks {
    /// Steps until this system's next event (>= 1), or u64::MAX when nothing is scheduled.
    pub next_due: fn(&Sim) -> u64,
    /// Moves this system's clocks `n` steps; nothing fires (`n <= next_due`).
    pub elapse: fn(&mut Sim, u64),
    /// Fires what is due now (its `next_due` is 0). May restart clocks, never at length 0.
    pub fire: fn(&mut Sim, &mut dyn Sink),
}
impl Hooks { pub const IDLE: Hooks = /* u64::MAX, no-op, no-op */; }

/// The fixed firing order of simultaneous events. Part of the save version: changing it changes replays.
pub(crate) const ORDER: [Hooks; 8] = [
    buffs::HOOKS, body::HOOKS, rarity::HOOKS, projects::HOOKS,
    farm::HOOKS, ranch::HOOKS, tracks::HOOKS, work::HOOKS /* the activity: work, fight, rest, dead */,
];

pub(crate) fn advance_by(sim: &mut Sim, mut left: u64, sink: &mut dyn Sink) {
    while left > 0 {
        let due = ORDER.iter().map(|h| (h.next_due)(sim)).min().unwrap_or(u64::MAX).max(1);
        let step = due.min(left);
        for h in &ORDER { (h.elapse)(sim, step); }
        sim.world.now = sim.world.now.plus(step);
        left -= step;
        let mut guard = 0u8;
        while let Some(h) = ORDER.iter().find(|h| (h.next_due)(sim) == 0) {
            (h.fire)(sim, sink);
            guard += 1;
            debug_assert!(guard < 64, "a clock restarted at length 0");
            if guard >= 64 { break; }
        }
    }
}
```

**Invariants** (each a review rule; together they give the split law):

1. Nothing changes between events. Every continuous rate (healing, favor regen,
   Rested drain, crop growth, fuel burn) is an `Every` that moves its value by one content-sized
   unit per firing; `Every` keeps its remainder.
2. Costs (wear) are paid at completions and swings, not per step.
3. Thresholds (auto-eat, auto-heal, auto-flee) are checked synchronously right
   after the event that changed the value, never as their own clock.
4. No clock restarts at 0: every action time is clamped to `min_time >= 1` step; validation refuses 0.
5. An attempt's length is fixed when it starts (a better tool equipped mid-attempt speeds the next).
6. `elapse` may read the activity (rarity counts only active steps): the activity changes only at a
   firing or a command, so it is constant inside a span.

### 4.5 Cost

One `Advance` with nothing due is one pass over 8 hooks. 24 h of a 3 s action ≈ 28.8k completions
plus body ticks; combat ≈ 2 swings/s ≈ 170k events per 24 h. Budget (bench, release, native):
24 h gathering ≤ 250 ms, 24 h combat ≤ 600 ms; slices keep each frame ≤ ~8 ms.

---

## 5. Units (`rules::units`)

```rust
macro_rules! scaled { /* derives: Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
                         Serialize, Deserialize (#[serde(transparent)]), cfg_attr(schema, JsonSchema) */ }

/// Skill and characteristic points, in millionths: 0..=100_000_000.
pub struct Pts(pub u32);
impl Pts {
    pub const SCALE: u32 = 1_000_000;
    pub const ZERO: Pts = Pts(0);
    pub const ONE: Pts = Pts(1_000_000);
    pub const MAX: Pts = Pts(100_000_000);
    pub const fn points(whole: u32) -> Pts;          // saturates at MAX
    pub const fn whole(self) -> u8;                  // integer part: unlocks key off it
    pub fn add_capped(self, by: Pts) -> Pts;         // never above MAX
    pub fn diff(self, other: Pts) -> i64;            // self - other, micro-points
}
/// Quality, nutrition, wounds, faith, favor: ten-thousandths, 0..=1_000_000.
pub struct Ql(pub u32);
impl Ql { pub const SCALE: u32 = 10_000; pub const MAX: Ql = Ql(1_000_000); pub const MIN_MADE: Ql = Ql(10_000);
          pub fn add_capped(self, by: Ql) -> Ql; pub fn sub_floor(self, by: Ql) -> Ql; }
/// Enchant power: ten-thousandths, may pass 100 (MAX 200.0000).
pub struct Power(pub u32);
/// A probability in parts per billion: ONE = 1_000_000_000.
pub struct Chance(pub u32);
impl Chance { pub const ONE: Chance = Chance(1_000_000_000); }
/// A multiplier in ten-thousandths: ONE = 10_000 (x1.0).
pub struct Mult(pub u32);
impl Mult {
    pub const ONE: Mult = Mult(10_000);
    pub fn apply(self, x: u64) -> u64;               // mul_div(x, self.0, 10_000)
    pub fn then(self, o: Mult) -> Mult;              // product, one floor
}
/// Time in engine steps (60 a second).
pub struct Steps(pub u64);
impl Steps { pub const PER_SECOND: u64 = 60; pub const fn secs(s: u64) -> Steps; pub fn plus(self, n: u64) -> Steps;
             pub fn clamp_u32(self) -> u32; }
pub struct Grams(pub u32);
/// What a thing is worth, in hundredths of a copper. `copper()` rounds down, `copper_up()` up.
pub struct Worth(pub u64);
/// Money in whole copper: 100 copper = 1 silver, 100 silver = 1 gold.
pub struct Coins(pub u64);

/// floor(a * b / d) through u128; saturates at u64::MAX; d == 0 gives 0.
pub const fn mul_div(a: u64, b: u64, d: u64) -> u64;
/// x times every multiplier, with one floor at the end (u128 accumulator, divided by 10_000^n).
pub fn apply_mults(x: u64, ms: &[Mult]) -> u64;
```

```rust
// units/dec.rs
pub trait Scaled: Copy {
    const DIGITS: u32;        // decimal places: Pts 6, Ql 4, Power 4, Mult 4, Chance 9 (as a fraction)
    const MAX_RAW: u64;
    fn from_raw(raw: u64) -> Self;
    fn raw(self) -> u64;
}
/// How content writes a scaled value: text ("23.5", "62%", "1/1000", "6s", "18kg", "1s 20c")
/// or a whole number meaning whole units. A RON float is an error naming the file and line:
/// "write decimals as text: \"23.5\"". More digits than the scale holds is an error (no rounding).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dec<T>(pub T);
impl<'de, T: Scaled> serde::Deserialize<'de> for Dec<T>;   // visit_u64 / visit_i64 / visit_str; never visit_f64
/// A signed decimal at T's scale (curve x values, margins): "-40", "12.5".
pub struct SDec<T>(pub i64, PhantomData<T>);

pub enum DecError { Empty, Float, TooManyDigits { max: u32 }, OutOfRange, BadSuffix(String), Negative }
pub fn parse_scaled(text: &str, digits: u32, max_raw: u64) -> Result<u64, DecError>;   // "62%" = 0.62
pub fn parse_duration(text: &str) -> Result<u32, DecError>;   // steps, rounded up; "0s" refused
pub fn parse_chance(text: &str) -> Result<Chance, DecError>;   // "62%", "0.5", "1/1000"
// a Worth: "0.15c" (two decimals), "15%c" (hundredths) or "0"; any other form is refused
pub fn parse_weight(text: &str) -> Result<Grams, DecError>;    // "18kg", "500g"
```

```rust
// units/curve.rs
/// A piecewise-linear integer curve, written in content as [("x", "y"), ...] at X's and Y's scales.
/// x strictly ascending; flat beyond the ends; linear between with one floor (i128).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Curve<X: Scaled, Y: Scaled> { points: Vec<(i64, i64)>, _units: PhantomData<(X, Y)> }
impl<X: Scaled, Y: Scaled> Curve<X, Y> {
    pub fn at_raw(&self, x: i64) -> i64;
    pub fn at(&self, x: i64) -> Y;                // clamped to 0..=Y::MAX_RAW
    pub fn is_monotonic(&self) -> bool;           // for validation of curves declared monotonic
}
```

---

## 6. Ids and the built content (`rules::ids`, `rules::content`)

```rust
// ids.rs: dense ids, valid only for one built Content; never saved
macro_rules! dense_id { ($($n:ident),*) => { $( #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash,
    Serialize, Deserialize)] #[serde(transparent)] pub struct $n(pub u16); )* } }
dense_id!(SkillId, CharId, GroupId, PageId, MaterialId, TagId, ItemId, ActionId, ToolKind, SlotId,
          ImproveId, LootId, CreatureId, AreaId, ShopId, ProjectId, TrackId, CropId, SpeciesId, RecipeId,
          EnchantId, BuffId, PrefixId);
/// An item instance (a tool, weapon, armour piece, corpse): from World.next_instance, deterministic.
pub struct InstanceId(pub u32);

/// String id <-> dense id for one kind. Ids are [a-z0-9_]+, unique per kind, sorted, so the dense
/// ids of a content version are stable.
pub struct Names<I> { by_name: BTreeMap<String, I>, names: Vec<String> }
impl<I: Copy + From<u16> + Into<u16>> Names<I> {
    pub fn get(&self, name: &str) -> Option<I>;
    pub fn name(&self, id: I) -> &str;
    pub fn len(&self) -> u16;
    pub fn ids(&self) -> impl Iterator<Item = I> + '_;
}
pub struct Table<I, T> { pub names: Names<I>, rows: Vec<T> }
impl<I: Copy + Into<u16>, T> Table<I, T> {
    pub fn get(&self, id: I) -> &T;              // ids come from this table: never out of range
    pub fn find(&self, name: &str) -> Option<(I, &T)>;
    pub fn iter(&self) -> impl Iterator<Item = (I, &T)>;
}
```

```rust
// content/mod.rs
pub struct ContentFile<'a> { pub path: &'a str, pub text: &'a str }

#[derive(Debug)]
pub struct Content {
    pub chars: Table<CharId, CharDef>,
    pub groups: Table<GroupId, GroupDef>,          // sidebar groups
    pub pages: Table<PageId, PageDef>,             // sidebar pages (roster.md §3)
    pub skills: Table<SkillId, SkillDef>,
    pub materials: Table<MaterialId, MaterialDef>,
    pub tags: Names<TagId>,
    pub tool_kinds: Names<ToolKind>,
    pub slots: Names<SlotId>,
    pub items: Table<ItemId, ItemDef>,
    pub actions: Table<ActionId, ActionDef>,
    pub improve: Table<ImproveId, ImproveDef>,
    pub loot: Table<LootId, LootDef>,
    pub creatures: Table<CreatureId, CreatureDef>,
    pub areas: Table<AreaId, AreaDef>,
    pub prefixes: Table<PrefixId, PrefixDef>,
    pub shops: Table<ShopId, ShopDef>,
    pub projects: Table<ProjectId, ProjectDef>,
    pub tracks: Table<TrackId, TrackDef>,
    pub crops: Table<CropId, CropDef>,
    pub species: Table<SpeciesId, SpeciesDef>,
    pub recipes: Table<RecipeId, RecipeDef>,
    pub enchants: Table<EnchantId, EnchantDef>,
    pub buffs: Table<BuffId, BuffDef>,
    pub tuning: Tuning,
    pub renames: Renames,                          // per kind: old string id -> new
    pub text: BTreeMap<String, String>,            // content display text, English, templates expanded
    // derived indexes, built once
    pub actions_of_skill: BTreeMap<SkillId, Vec<ActionId>>,
    pub items_with_tag: BTreeMap<TagId, Vec<ItemId>>,
    pub children: BTreeMap<SkillId, Vec<SkillId>>,
    pub fingerprint: u64,                          // mix of every file's bytes (rules-side, for the ring)
}
impl Content {
    /// Parses, expands templates, resolves every reference to dense ids and validates. Collects
    /// every problem (never only the first), each with file and line (`line_of(text, "\"<id>\"")`).
    pub fn build(files: &[ContentFile<'_>]) -> Result<Content, Vec<ContentError>>;
}
```

Built rows (each in `content/kinds/<kind>.rs`, fields only grow):

```rust
pub struct CharDef { pub id: String, pub group: String, pub start: Pts, pub base: Pts,
                     pub per_point: Vec<Modifier> /* applied per whole point above `base` */ }
pub struct GroupDef { pub id: String, pub sort: u16, pub icon: String }
pub struct PageDef { pub id: String, pub group: GroupId, pub layout: PageLayout, pub hosts: Vec<SkillId>,
                     pub tabs: Vec<TabDef>, pub icon: String, pub sort: u16 }
pub enum PageLayout { Cards, Workbench, Combat, Sheet, Plots, Pens, Shrine, Meditation, Kitchen, Character, Roads }
pub struct TabDef { pub id: String, pub skills: Vec<SkillId>, pub kinds: Vec<ActionKind>, pub group: Option<String> }

pub enum SkillKind { Main, Tool, Combat, Passive }
pub struct SkillDef {
    pub id: String, pub kind: SkillKind, pub parent: Option<SkillId>, pub parent_share: Mult,
    pub chars: Vec<(CharId, Mult)>,      // share of this skill's pre-tool gain each characteristic gets
    pub start: Pts, pub fail_gain: Mult, // Mult(0): no gain on failure (lock picking)
    pub page: Option<PageId>, pub icon: String, pub phase: u8,
}

pub enum MaterialClass { Wood, Metal, Stone, Clay, Cloth, Hide, Plant, Food, Other }
pub struct MaterialDef { pub id: String, pub class: MaterialClass, pub tier: u8,
                         pub difficulty: Pts, pub improve_difficulty: Pts, pub value: Mult, pub ink: String }

pub struct ItemDef {
    pub id: String, pub stack: bool, pub tags: Vec<TagId>, pub material: Option<MaterialId>,
    pub weight: Grams, pub value: Worth /* at QL 50 */, pub icon: String,
    pub tool: Option<ToolDef>, pub equip: Option<EquipDef>, pub food: Option<FoodDef>,
    pub improve: Option<(ImproveId, SkillId)>, pub corpse_of: Option<CreatureId>,
    pub keeps_rarity_of: Option<ItemId>,  // a head or blade's rarity carries to the finished tool
}
pub struct ToolDef { pub kind: ToolKind, pub skill: Option<SkillId> /* a weapon's, used as a tool */ }
pub struct EquipDef { pub slot: SlotId, pub also: Option<SlotId>, pub mods: Vec<Modifier>, pub weapon: Option<WeaponDef>, pub armour: Option<ArmourDef>, pub shield: Option<SkillId> }
pub struct WeaponDef { pub skill: SkillId, pub damage: (Ql, Ql), pub kind: DmgKind, pub swing: u32 /* steps */ }
pub struct ArmourDef { pub zone: Zone, pub reduce: BTreeMap<DmgKind, Mult>, pub slows: Mult, pub set: Option<String> }
pub struct FoodDef { pub nutrition: Ql, pub complexity: u8, pub heal: Ql }

pub enum ActionKind { Gather, Make, Improve, Enchant, Rest, Butcher, Build, Tend, Pray, Meditate, Practice }
pub struct ActionDef {
    pub id: String, pub skill: SkillId, pub kind: ActionKind, pub tab: Option<String>,
    pub time: u32, pub min_time: u32,                 // steps (>= 1)
    pub difficulty: Pts, pub requires: Vec<Req>,
    pub tool: Option<ToolUse>, pub station: Option<ProjectId>,
    pub inputs: Vec<Input>, pub fail_consumes: Mult, pub outputs: Vec<Output>, pub extra: Option<LootId>,
    pub source_cap: Option<Ql>,                       // a gather node's QL cap
    pub ql_spread: (Mult, Mult),                      // e.g. (0.60, 1.00) of the target
    pub base_gain: Pts /* per 10 s of attempt */, pub fail_gain: Option<Mult>,
    pub rarity: bool, pub never_fails: bool, pub hidden: bool,
    pub effects: Vec<Effect>, pub daily: Option<Daily>, pub icon: Option<String>,
}
pub enum Req { Skill(SkillId, Pts), Station(ProjectId), Track(TrackId, u8), Item(ItemId), Upgrade(String) }
pub enum Input { Item { item: ItemId, count: u32, min_ql: Option<Ql> }, Tag { tag: TagId, count: u32, min_ql: Option<Ql> } }
pub struct ToolUse { pub kind: ToolKind, pub need: Need /* Required | Helps */ }
pub struct Output { pub item: ItemId, pub count: (u32, u32), pub chance: Chance }
pub enum Effect { Buff(BuffId), ProjectPart(ProjectId), Faith(Ql), Favor(Ql), Discover(ActionId), Rested(u32) }
pub struct Daily { pub free: u16, pub then: Mult }      // completions per game day at full effect, then this

pub struct ImproveDef { pub id: String, pub steps: Vec<ImproveStepDef> /* one pass, in order */, pub restore: TagId }
pub struct ImproveStepDef { pub id: String /* text step.<id> */, pub uses: ImproveStep }

pub struct LootDef { pub id: String, pub rolls: u8, pub nothing: u32, pub entries: Vec<LootRow>, pub always: Vec<LootRow> }
pub struct LootRow { pub item: ItemId, pub weight: u32, pub count: (u32, u32), pub ql: Option<(Ql, Ql)> }

pub enum DmgKind { Crush, Slash, Pierce, Bite, Burn, Cold, Acid }
pub enum Zone { High, Mid, Low }
pub struct CreatureDef { pub id: String, pub wounds_max: Ql, pub attack: Pts, pub defense: Pts, pub swing: u32,
                         pub damage: (Ql, Ql), pub kind: DmgKind, pub armour: BTreeMap<DmgKind, Mult>,
                         pub weak: Option<Zone>, pub loot: LootId, pub corpse: Option<ItemId>,
                         pub respawn: u32, pub prefixes: Vec<PrefixId>, pub icon: String }
pub struct AreaDef { pub id: String, pub requires: Vec<Req>, pub foes: Vec<(CreatureId, u32)>, pub icon: String }
pub struct PrefixDef { pub id: String, pub weight: u32, pub mods: Vec<Modifier>, pub loot_bonus: Mult }

pub struct ShopDef { pub id: String, pub offers: Vec<Offer> }
pub struct Offer { pub give: Give, pub price: Worth /* of one */, pub pack: u32 /* units a purchase */, pub growth: Mult, pub limit: Option<u16>, pub requires: Vec<Req> }
pub enum Give { Item { item: ItemId, ql: Ql }, BankSlots(u16), Upgrade(String) }

pub struct ProjectDef { pub id: String, pub parts: Vec<(ActionId, u16)>, pub mods: Vec<Modifier>, pub fuel: Option<FuelDef>, pub icon: String }
pub struct TrackDef { pub id: String, pub group: Option<String>, pub exclusive: bool, pub options: Vec<TrackOption> }
pub struct TrackOption { pub id: String, pub levels: Vec<TrackLevel> }
pub struct TrackLevel { pub requires: Vec<Req>, pub cooldown: u64 /* steps */, pub mods: Vec<Modifier>, pub unlocks: Vec<ActionId> }
// crops, species, recipes, enchants, buffs: declared in 0201, filled by their systems' tickets.
```

`Tuning` (one struct per system, each in its own file, each `Default`):

```rust
pub struct Tuning { pub core: CoreTuning, pub body: BodyTuning, pub rarity: RarityTuning,
                    pub combat: CombatTuning, pub faith: FaithTuning, pub farm: FarmTuning,
                    pub ranch: RanchTuning, pub start: StartTuning }
pub struct CoreTuning {
    pub success: Curve<Pts, Chance>,        // x: margin (eff - difficulty), signed
    pub chance_factor: Curve<Chance, Mult>, // 1.0 at 50%, ~0.2 at the ends (Wurmpedia: peak near 50%)
    pub headroom: Curve<Pts, Mult>,         // gain falls as the skill nears 100
    pub outgrown_foe: Curve<Pts, Mult>,     // what a foe still teaches, by skill - the level it is a match for
    pub outgrown_work: Curve<Pts, Mult>,    // the same for work, by skill - difficulty
    pub speed: Curve<Pts, Mult>,            // attempt time by effective skill
    pub tool_bonus: Curve<Ql, Pts>,         // effective-skill bonus from tool QL
    pub tool_speed: Curve<Ql, Mult>,
    pub ql_from_skill: Curve<Pts, Ql>,      // gathering target by effective skill
    pub ql_cap_make: Curve<Pts, Ql>,        // making: what skill allows
    pub char_bonus: Curve<Pts, Pts>,        // linked characteristic -> effective skill
    pub fam_level: Curve<Pts /* completions as whole points */, Pts /* level 0..100 */>,
    pub fam_bonus: Curve<Pts, Pts>, pub fam_speed: Curve<Pts, Mult>, pub fam_floor: Curve<Pts, Mult>,
    pub wear_every: u32 /* steps of use */, pub wear_share: Mult,                                    // §9.5
    pub parent_divisor: u32, pub tool_skill_divisor: u32, pub tool_skill_share: Mult, pub tool_practice: Vec<PracticeTuning> /* a kind of tool and its share */, pub char_headroom: Curve<Pts, Mult>,
    pub gain_cap: Pts,                      // Wurmpedia: one attempt gains at most 1.00
    pub upgrade_limit: Curve<Pts, Ql>, pub upgrade_difficulty: Curve<Ql, Pts>, pub upgrade_gain: Curve<Ql, Ql>,
    pub upgrade_room: Curve<Ql, Mult>, pub upgrade_help: Curve<Ql, Mult>, pub clean_bonus: Mult,      // §9.6
    pub restore_by: Ql, pub restore_time: u32 /* steps */, pub upkeep_from: Ql,                       // §9.6
    pub offline_cap: u64 /* seconds */, pub price_by_ql: Curve<Ql, Mult>, pub sell_ratio: Mult,
}
```

---

## 7. State, commands, events, refusals

### 7.1 `World` (saved and hashed) and `Sim`

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct World {
    pub seed: u64,
    pub rng: Rngs,
    pub now: Steps,
    pub skills: Vec<Pts>,                           // by SkillId; all of them from day one
    pub chars: Vec<Pts>,                            // by CharId
    pub familiarity: BTreeMap<ActionId, u32>,       // completions; the level is derived
    pub bank: Bank,
    pub equipped: BTreeMap<SlotId, InstanceId>,
    pub coins: Coins,
    pub activity: Activity,
    pub behind: Vec<Activity>,                      // what `back` goes back to in turn, the next first
    pub back: Activity,                             // what bringing a thing back to its best goes back to; left out of hash and save while idle
    pub queue: queue::Queue,
    pub body: body::Body,
    pub buffs: buffs::Buffs,
    pub rarity: rarity::RarityClock,
    pub projects: projects::Projects,
    pub farm: farm::Farm,
    pub ranch: ranch::Ranch,
    pub tracks: tracks::Tracks,
    pub kitchen: kitchen::Kitchen,
    pub settings: PlaySettings,                     // larder rules, toggles the rules read
    pub stats: Stats,                               // u64 counters (completions, kills, made...)
    pub upgrades: BTreeSet<String>,                 // bought upgrades by content id
    pub shops: shop::Shops,                         // purchases per (shop, offer); left out of hash and save while empty
    pub next_instance: u32,
    pub away: Option<AwayRun>,
}

pub struct Sim { pub content: Arc<Content>, pub world: World }
impl Sim {
    pub fn new(content: Arc<Content>, seed: u64) -> Sim;      // from tuning.start: skills, chars, bank, tools, coins
    pub fn plan(&self, action: ActionId, target: Option<InstanceId>) -> Result<Plan, Refusal>;
    pub fn mods(&self) -> Mods;
    pub fn hash(&self) -> StateHash;                          // state_hash(&self.world), never fails for World
    pub fn unlocked(&self, action: ActionId) -> bool;
}
pub enum Never {}
impl TurnRules for Sim {
    type Command = Command; type Event = Event; type Error = Refusal; type Outcome = Never;
    fn check(&self, c: &Command) -> Result<(), Refusal>;
    fn apply(&mut self, c: &Command) -> Result<Vec<Event>, Refusal>;   // check first; never half-applies
    fn legal_commands(&self) -> Vec<Command>;   // fixed order: Stop; Start each unlocked affordable action;
                                                // Fight each open area; Advance{36_000}; Sell half of each unlocked stack
    fn outcome(&self) -> Option<Never> { None }
}
```

### 7.2 `Activity`

```rust
pub enum Activity {
    Idle,
    Working(Work),
    Fighting(Box<combat::Fight>),
    Dead { timer: Countdown },
}
pub struct Work {
    pub action: ActionId,
    pub target: Option<InstanceId>,      // improve, enchant
    pub timer: Countdown,                // this attempt; its length fixed when it started
    pub until: Until,
    pub done: u32,
    pub step: Option<ImproveStep>,       // improving: what this attempt uses
    pub upkeep: u32,                     // steps at its front spent keeping up its tool
}
pub enum Until { Forever, Count(u32), QlAtLeast(Ql) }
pub enum ImproveStep { Tool(ToolKind), Material(TagId) }
```

### 7.3 Commands

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    Advance { steps: u32 },
    Away { seconds: u64 },
    CatchUp { steps: u32 },
    Start { action: ActionId, target: Option<InstanceId>, until: Until },
    Stop,
    Bank(bank_cmd::BankCmd),     // Sell { what: Holding, count: u64 }, SellBelow { item: Option<ItemId>, below: Ql }, Bundle { what, count }, BundleOf { key, pick, count }, SellBundles { key, count }, BreakUp { key, count }, Lock { what, on }, Split { item, below: Option<Ql> }
    Gear(gear::GearCmd),         // Wear(instance), in its item's slot
    Shop(shop::ShopCmd),         // Buy { shop, offer: u16, count: u32 }
    Body(body::BodyCmd),         // Eat { item: ItemId, count: u32 }, SetLarder(LarderRules)
    Queue(queue::QueueCmd),      // Push(Order), Remove(u8), Clear
    Fight(combat::FightCmd),     // Engage { area, creature: Option<CreatureId> }, Flee, SetMode(FightMode), SetStance(Zone), SetAutoHeal { below: Ql }
    Project(projects::ProjectCmd),
    Farm(farm::FarmCmd),
    Ranch(ranch::RanchCmd),
    Track(tracks::TrackCmd),     // Choose { track, option }, Renounce { track }
    Kitchen(kitchen::KitchenCmd),
    Setting(settings::SettingCmd),
    #[cfg(feature = "cheats")]
    Cheat(cheat::CheatCmd),      // Grant { item, count, ql }, SetSkill { skill, to: Pts }
}
pub enum Holding { Stack(StackKey), Instance(InstanceId) }
```

Prayer, meditation, butchering, building a project part, tending a plot and
enchanting are **actions** started with `Start`: they share the one engine, its timers and its
offline behaviour.

### 7.4 Events and sinks

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum Event {
    Completed { action: ActionId, success: bool },
    Gained { skill: SkillId, by: Pts },
    CharGained { ch: CharId, by: Pts },
    Whole { skill: SkillId, level: u8 },                  // crossed N.000000: the "level up" moment
    Got { key: StackKey, count: u64, ql: Ql },
    Made { instance: InstanceId, item: ItemId, ql: Ql },
    Used { key: StackKey, count: u64 },
    Improved { instance: InstanceId, item: ItemId, from: Ql, ql: Ql, clean: bool },   // a pass ended
    Restored { instance: InstanceId, item: ItemId, ql: Ql },   // up to its best
    CantRestore { item: ItemId, tag: TagId },
    Rarity { tier: Rarity, item: ItemId, instance: Option<InstanceId>, how: How },
    NotPassed { item: ItemId }, RareLeft { item: ItemId, tier: Rarity, why: StopReason },
    LuckLost { action: Option<ActionId> },
    Ate { item: ItemId, ql: Ql },
    Stopped { why: StopReason }, WentBack { to: ActionId },
    Sold { item: ItemId, count: u64, ql: Ql }, Bought { item: ItemId, count: u64, ql: Ql },   // 0210: conservation's sold and bought
    Coins { delta: i64 },
    Combat(combat::CombatEvent),
    Project(projects::ProjectEvent), Farm(farm::FarmEvent), Ranch(ranch::RanchEvent), Track(tracks::TrackEvent),
    AwayOver(Box<AwayReport>),
}
pub enum StopReason { OutOfInputs(ItemId), NoTool(ToolKind), OutOfAny(TagId), UntilMet, BankFull, Died, Rule(Cow<'static, str>) }   // Deserialize too: saved in an open away run's report

pub trait Sink { fn push(&mut self, e: Event); fn now(&mut self, _now: Steps) {} }   // `now`: advance_by's time before each pass's firings (the report's stop time)
/// Live sink: coalesces Gained/Got/Used of the same key within one command, keeps at most `cap`.
pub struct VecSink { pub events: Vec<Event>, pub cap: u16, pub dropped: u32 }
impl Sink for VecSink {}
impl Sink for AwayReport {}    // folds into counts; skills/chars are read from the world after each CatchUp slice
impl Sim { pub fn apply_to(&mut self, c: &Command, sink: &mut dyn Sink) -> Result<(), Refusal>; }   // apply into any sink (checked first)
```

**The state never reads a sink.** A property runs the same commands through both sinks and
compares hashes.

### 7.5 Refusals

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Unknown,                        // an id this content doesn't have
    Locked(Req),                    // a requirement not met
    NoTool(ToolKind),
    NoInputs(ItemId),
    NoStation(ProjectId),
    NoTarget,
    BankFull,
    NotEnoughCoins { need: Coins },
    CatchingUp,                     // an away run is open
    NotCatchingUp,                  // CatchUp with no run
    Busy,
    NotYet,                         // the system's ticket hasn't landed (stubs)
    Rule(&'static str),             // a system's own refusal: the text key, e.g. "refused.priest_cannot_improve"
}
```

---

## 8. Luck (`rules::luck`)

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rngs { pub work: SimRng, pub rarity: SimRng, pub loot: SimRng, pub combat: SimRng, pub world: SimRng }
impl Rngs { pub fn new(seed: u64) -> Rngs; }      // SimRng::stream(seed, "work") etc.

/// Exactly N raw draws, taken whether used or not.
pub struct Draws<const N: usize>(pub [u32; N]);
pub fn draws<const N: usize>(rng: &mut SimRng) -> Draws<N>;     // N x next_u32
/// x < p in parts per billion, from one raw u32: (u64::from(x) * 1e9) >> 32 < p. Bias < 1 in 4e9, frozen.
pub fn ppb_hit(x: u32, p: Chance) -> bool;
/// A value in lo..=hi from one raw u32 (multiply-shift), for spreads and counts.
pub fn span(x: u32, lo: u64, hi: u64) -> u64;
/// A weighted index from one raw u32 (multiply-shift over the total); None when the total is 0.
pub fn pick_weighted(x: u32, weights: &[u32]) -> Option<usize>;
```

Fixed counts: a work completion draws **6** (`success, ql, rarity, fail_kind, loot, spare`), a
swing **4**, a loot roll **2 per roll**, a wait for a lucky moment **1**, a spawn **2**. The unused ones are
spare slots so a later content version can add a roll without shifting anything. Golden tests
freeze the first 200 outputs of each helper on 3 seeds; changing one is a save version change.
`mix64(world.seed ^ id_hash)` (stateless) picks personal meal talents.

---

## 9. The action engine (`rules::work`)

### 9.1 `Plan` (pure, shared with the UI)

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub action: ActionId,
    pub eff: Pts, pub difficulty: Pts, pub margin: i64,
    pub chance: Chance,
    pub steps: u32,                       // this attempt's length
    pub ql: (Ql, Ql),                     // expected output QL range
    pub gain: Pts, pub gain_fail: Pts,    // per attempt, after multipliers
    pub gain_per_hour: Pts,               // expected, at this chance
    pub made_per_hour_milli: u64,         // expected outputs per hour x1000
    pub stars: u8,                        // 1..=5 from chance_factor x headroom
    pub tool: Option<InstanceId>,         // the best owned tool of the kind
    pub takes: Vec<Take>,                 // what each input takes, and its QL
    pub missing: Vec<Refusal>,            // why it can't run (empty: it can)
    pub upgrade: Option<UpgradePlan>,     // the step of a pass, the limit, the part it adds
    pub restore: Option<RestorePlan>,     // a worn thing: the quality it is brought back to
}
pub struct Take { pub item: ItemId, pub from: Source, pub count: u32, pub ql: Ql }
pub enum Source { Stack(StackKey), Instances(Vec<InstanceId>) }   // instances: a tool's head
```

Cards and recipe details are built from `Sim::plan`, so a card can never promise a chance the
rules don't roll.

### 9.2 One completion, in a fixed order (`work::complete`)

Steps 1 to 10 are `work::once(sim, job, length, sink)`, which other systems call for an attempt made
while the character does something else (a cut between two fights).

1. Plan the attempt that just ended (`Plan` with the tool and takes as they are now).
2. Inputs and tool present? If not: `Stopped { OutOfInputs | NoTool }` before any draw; the queue's
   next order starts, else `Idle`.
3. Draw `Draws<6>` from `rng.work`.
4. Success: `never_fails` or `ppb_hit(d[0], plan.chance)`.
5. Consume inputs (all on success; on failure `fail_consumes` of them, floored; none on a success
   whose `d[3]`, read from its top, hits the plan's `refund`). The ware the plan uses is kept and draws nothing. The first use of
   each kind is kept in `records.wares` and told once (`ware::used`, `WareUsed`).
6. Success → outputs with QL (§9.4) into the bank (`Got`/`Made`), twice what stacks when `d[3]` hits
   the plan's `double`; `extra` loot from `rng.loot`. A `Build` of a project sets a piece of it
   instead (§10.6). An upgrade works on its item instead,
   success or not (`improve::apply`, §9.6).
7. Rarity: a lucky job that worked → tier from `d[2]` (§10.3); rare units used → `rng.rarity`.
8. Gain (§9.3) for the skill, its parent, its characteristics and the tool skill; `Whole` events.
9. Familiarity `+1`.
10. Tool wear, by the attempt's length (§9.5).
11. The next attempt.
12. Next attempt: `until` met → `Stopped { UntilMet }` and the queue; else the tool is kept up
    if it is due (`improve::upkeep`), and a new `Countdown::new(plan.steps + upkeep)` from a fresh plan.

**Veins and caskets** (tickets 0385 to 0389). An action with a `face` is a rock face:
its attempt's `d[4]`, which its certain output leaves unused, is read against
`veins::odds`, and a hit opens a vein in `World.veins`. Ore (an action with a `vein`)
is refused with none open. The next attempt at the face starts the vein as an errand
(`Until::Due`), so `World.back` holds the rock; a vein mined by hand goes on at its
face when it is empty. Work at the rock ends only when nothing there can go on
(`work::dig_on`): a search whose vein stays open goes on at the face. Of several open veins the
hardest that has room goes first; one passed over for want of room is told once (`VeinEvent::NoRoom`,
`AwayReport.no_room`). Ore with no room in the bank goes to the hold (`crate::hold`), as all that is gathered,
found or harvested does (`hold::bring_in`; `Bank.hold`, which nothing that counts the bank's stock reads). What can wait
where it is, ore, a grown tree, a ripe crop, an animal's store, is refused instead (`BankFull`) once it would throw
something away (`hold::takes`). A `Prospect` (`seeks`) opens a vein with each success. A success
of a casket's skill (`caskets::worked`) draws from `rng.world` at a chance of the
attempt's length over the casket's `every`, and counts for the trail's step.

### 9.3 Effective skill, chance and gain

```
eff  = skill
     + parent / tuning.parent_divisor                     (10)   [Wurm: parents help children]
     + tool_skill / tuning.tool_skill_divisor             (10)    a weapon used as a tool: Axes, in felling
       or skill x its kind's share in tuning.tool_practice (1 to 5%) with a hand tool
     + tool_bonus(tool QL)                                Curve
     + char_bonus(linked characteristic, primary)         Curve: 0 at 10, +2 at 40, +5 at 100 [tune]
     + fam_bonus(familiarity level)                       Curve: up to +5 [tune]
     + Mods.value(Effective(skill))                       rarity, enchants, stations, tracks
margin = eff - difficulty(action, material, target QL)    i64 micro-points
chance = Mods(Chance) over tuning.success.at(margin), clamped [1%, 99%] unless never_fails

gain = base_gain x steps/600                    linear in attempt time (Wurmpedia)
     x chance_factor(chance)                    peak at 50% (Wurmpedia)
     x headroom(skill)
     x lesson.share(skill)                      `Lesson::{Foe, Work}(level)`: little from what is far
                                                below (`outgrown_foe`, `outgrown_work`), at least 1
     x (success ? 1 : fail_gain)                0 for no-gain-on-fail skills
     x Mods.mult(Gain(skill))                   Rested x1.5, talents, the meal,
                                                rarity tick
gain = min(gain, tuning.gain_cap)               1.000000 per attempt (Wurmpedia)
```

One `apply_mults` product, one floor. Every `Basis` names its `Lesson`; a parent that has outgrown the
lesson further than its child gets its share by its own level. The parent gains `gain_pre_tool x parent_share`, the
characteristics `gain_pre_tool x share x char_headroom(char)`, the tool skill
`gain_pre_tool x tool_skill_share`, where `gain_pre_tool` is a second product without tool and
gear modifiers (Wurm: tool bonuses don't carry to the parent). Characteristics rise over weeks.

### 9.4 QL out

```
Gather:  target = min(source_cap, ql_from_skill(eff)) + rarity_ql_bonus(tool)
Make:    target = min(ql_cap_make(eff), weighted_input_ql + tool_term(tool QL))
         where `ql_by: Inputs` (a patient's thanks), the second alone
spread:  lo = max(ql_spread.0, fam_floor(level)), hi = ql_spread.1
ql     = clamp(target x span(d[1], lo, hi), Ql::MIN_MADE, Ql::MAX)       one floor
```

A new item starts below its potential on purpose; upgrading raises it.

### 9.5 Tools and wear

- `gear::best_tool(content, world, bank, (kind, skill))` says which owned instance whose
  `ToolDef.kind` matches is used, and nothing else does (a test reads the source for it): the item
  picked for the work's skill, else the one picked for all work, while one of it is owned; among those
  left the highest `gear::tool_rank` (QL, and what its rarity and metal count for), then the lowest
  `InstanceId`. `Need::Required` refuses without one, `Need::Helps` runs slower without.
- `PlaySettings.tools` keeps the picks (`SettingCmd::Tool`). `in_use::Role::ToolFor(kind, skill)` is the
  role of a skill with one of its own; `Role::Tool(kind)` is all other work.
- **A tool's metal** is a source of modifiers of its own: `mods::Gathered::of` takes the tool in hand and
  adds `gear::tool_mods` after the lasting ones, so `Speed`, `Chance` and `Double` are read where they
  always are. `Ql` is read by `gear::more_ql` and `Wear` by `gear::metal::wear_every` alone. Its `Double`
  becomes a `Refund` where there is no second one (`gear::metal::second`).
- Wear is by time, in one place (`gear::wear`): `Instance.used` counts the steps of use, and each
  `wear_every` of them takes `wear_share` of the quality the thing has, never below `Ql::MIN_MADE`.
  A tool counts its attempt, a weapon its swing, a shield and worn armour the foe's swing, and death
  `death_wear`. So no content, speed or skill can wear a thing faster: 12 hours take 7%.
- `Instance.best` is the best quality it has been; nothing breaks, and no work stops for wear.
- Time: `steps = max(min_time, time x speed(eff) x tool_speed(tool QL) x fam_speed x Mods(Speed))`.
  Gain is linear in steps, so speed raises items per hour, not gain per hour (Wurm).
### 9.6 Improving

- **Back to its best first**: while `ql < best` an attempt is a `RestorePlan`: one unit of the
  profile's `restore` (the plainest), `restore_time` at any skill, up to `restore_by` quality, no
  requirement asked, no failure, no familiarity; its gain is scaled by what it brings back. Every
  tool, weapon and shield has a profile; one with no steps does only this. With nothing to do it with,
  a thing that lost less than `upkeep_from` is upgraded from where it is, unless the work goes `until`
  its best or less: then it lacks the material (`Sim::plan_until`).
- Work `until` its best or less (`improve::catches_up`) keeps what it took the place of in
  `World.back` and goes back to it when it is over (`work::again`: the work from a fresh attempt, the
  fight from a new foe), live, away and after a save alike. Then nothing is `Stopped`; short of
  material it says `CantRestore`. An errand begun during another goes back to that one first:
  `World.behind` holds the rest of what waits. `Stop` or any other start forgets it.
- As the character works (`improve::upkeep`, off by `PlaySettings.no_upkeep`): a tool or a thing
  fought with that lost `upkeep_from` gets one unit's worth back before the next attempt, or between
  two foes, and the time goes on the front of it (`Work.upkeep`). `CantRestore` is said once, as the
  loss passes the line.
- Start: `Start { action: improve_<profile>, target: Some(instance), until: QlAtLeast(q) | Forever }`;
  refused when `Mods.blocks(Improve)` (an ordained priest, `Refusal::Rule("refused.priest_cannot_improve")`) [D03].
- A **pass** is the profile's steps in order; `Instance.pass` keeps how far it is, whether a step
  missed and what the good ones set aside, so a stopped pass resumes. `Tool(kind)` uses the best
  owned tool and wears it; `Material(tag)` uses 1 unit (the pinned stack, else the best), hit or miss.
- `base = Parts::pre_tool()`; `limit = upgrade_limit(base)`; `Q` the item's quality; `q` the tool's or the
  material's:
  `chance = chance_of(eff - upgrade_difficulty(Q) - material.improve_difficulty)`;
  `part = upgrade_gain(Q) x upgrade_room(limit - Q) x upgrade_help(q - Q) / steps`, one floor.
- At the pass's end `Q = min(limit, Q + parts)`, the parts `x clean_bonus` with no miss, never below
  `Q`; `Improved` is said. `QlAtLeast` is met, or the limit reached (`stopped.at_limit`), only there;
  `Forever` goes on at the limit, which the gain raises.
- `improve::forecast` says the way back, the passes, time, materials and what runs out, by expected values.

### 9.7 Familiarity (our per-action proficiency)

`world.familiarity[action] += 1` per completion, success or not. Level `fam_level(completions)`
0-100. Rewards are tuning curves: effective-skill bonus, speed, QL-spread floor. Never spent,
never pooled (Melvor's pool is not ours).

---

## 10. The other systems (shapes; each its ticket's file)

### 10.1 Bank (`state/bank.rs`)

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct StackKey { pub item: ItemId, pub rarity: Rarity, pub tier: u8 /* 0, or 1 = "below the split" */ }
pub enum Rarity { Common, Rare, Supreme, Fantastic }
pub struct Lot { pub count: u64, pub ql_sum: u64 }        // units of one fine band; ql_sum = Σ ql_raw x count
pub enum Pick { Best, Worst, Only(Band) }                 // which units go first
pub struct Stack { pub count: u64, pub ql_sum: u64, pub locked: bool, lots: Arc<Vec<Lot>>, top: Ql }   // the sums of the lots'
impl Stack {
    pub fn ql(&self) -> Ql;                   // ql_sum / count, floor; Ql(0) when empty
    pub fn put(&mut self, n: u64, ql: Ql);    // Wurm combines by weight; every unit of an item weighs the same
    pub fn take(&mut self, n: u64) -> Ql;     // the best first; returns the average taken
    pub fn take_as(&mut self, n: u64, pick: Pick) -> Lot;   // in a lot proportional: ql_sum -= ql_sum x n / count (one floor)
    pub fn peek(&self, n: u64, pick: Pick) -> Option<Ql>;   // what take_as would, changing nothing
}
pub struct Instance { pub item: ItemId, pub ql: Ql, pub best: Ql, pub used: u32, pub rarity: Rarity,
                      pub enchants: BTreeMap<EnchantId, Power>, pub locked: bool }
pub struct Bank { pub stacks: BTreeMap<StackKey, Stack>, pub instances: Singles,
                  pub splits: BTreeMap<ItemId, Ql>, pub slots: u16, pub best_known: BTreeSet<ItemId> }
impl Bank { pub fn used(&self, content: &Content) -> u16; pub fn has_room_for(&self, content: &Content, key: StackKey) -> bool; }
```

`Singles` is a map of the instances by their ids that also knows which are of an item (`of`,
`of_items`). Plain copies are counted, not kept one by one: item and rarity -> quality -> how many (ADR-0019);
the pages ask `pages/alike.rs` what a tray of them comes to, which is worked out once and kept until they change. `Content.uses` lists the items that are a tool of a kind, a
weapon, a shield, a home thing and so on. So a plan or a blow asks for the few things it needs and
never goes over all that is held: with metal tools and their parts that is over a thousand (0703).

The pantry (0217) is no second store: its stacks are in `stacks` too, and only take no slot.
`Content::in_pantry(item)` says which those are, from the content and never from a save.

A stack keeps a `Lot` for each whole point of quality it has units of (`Fine`), the worst first: ADR-0021. The six
colored `Band`s are ranges over them. A save writes the lots of a stack as one text, in columns (`save::dto::lots`).
One from before ticket 0725 has six bands or none: each becomes the lot of its average.

A stack of an item in `best_known` (what stacks and helps at home, `home::stacks`; from the content, never saved)
knows its best unit, `top`, where it is better than the last lot's average (ticket 0702). That unit is one of the
lot's: it goes first with `Best`, else last, at its own quality, and the others at the average of the rest. So a
poorer unit put in never lowers what `peek(1, Best)` says. Everything goes in through `Bank::put_lot` and `Bank::join`.

`PlaySettings.picks` keeps, by action, which units it takes (`SettingCmd::Pick`; `Best` where nothing
is kept). `Plan.takes` says it for each input (`Take.pick`), and a completion takes just those. With
`Only(band)` what lacks is `Refusal::NoInputsIn` or `NoneIn`, and the work stops with
`OutOfInputsIn` or `OutOfAnyIn`. Loads, upgrades and their forecast follow it; bait, prayers and
bringing a worn thing back take the worst (`Bank::pick_plainest`).

Tag inputs take the stack the player pinned for that action (`PlaySettings.pins`), else the
one whose units, taken as the action picks, are of the highest QL (the lowest with the worst first;
then lowest `ItemId`). An input that doesn't stack (a tool's head) takes instances in the same order,
then the lowest `InstanceId`: never one that is locked, worn, worked on or
the tool in hand; a failure uses up the last of them first. What gathering brings
(`ActionDef::gathers_on`: a `Gather`, and work that only finds), as a kill's drops, goes to the hold where the
bank has no room (`AwayReport.held`), and it never stops for that, but for what waits where it is
(`ActionDef::leaves`). A craft and a corpse need room for all.

### 10.2 Modifiers (`mods.rs`)

A modifier is a target and how it changes (`Modifier { target, op }`), as content writes it:
`(target: Speed(Skill("mining")), op: Pct("-2%"))`. Every source gives an iterator of
`(&Modifier, times)`; a bonus that grows with quality is one row counted more times.

```rust
pub fn lasting(content, world) -> impl Iterator<Item = (&Modifier, i64)>;    // projects, home, worn things, ...
pub fn everything(content, world) -> ...;                                    // the characteristics, then lasting
pub fn for_work(content, world, def) -> ...;                                 // lasting, and what helps this work by itself
pub fn faster(content, world, def, steps) -> u32;                            // steps x (1 + slower) / (1 + faster)
pub fn faster_swing(content, world, steps) -> u32;
pub fn again(content, world, def, |t| ..) -> Chance;                         // Double, Refund: at most half
pub fn prices(content, world) -> Mult;                                       // Prices, in trade::Goods' one floor
```

`lasting` is the one list (ADR-0015): a system chains one line there. `Pct("-2%")` on a time is
2% faster: 2% more jobs an hour, whatever else helps. It goes under the action's shortest time,
and skill an hour stays the same, as gain is linear in time. A chance from here is added where a
meal's is, after the skill gained is worked out. The characteristics act through data
(`CharDef.per_point`), before the shortest time. `mods.rs`'s table says who reads each target; a
target nobody reads yet waits for its system.

### 10.3 Rarity (`rarity.rs`, `rarity/{gives,pass}.rs`)

```rust
pub struct RarityClock { pub next: Countdown /* length 0: not drawn yet */, pub lucky: bool }
pub type Finds = BTreeMap<ItemId, [u32; 3]>;                 // World.finds
Command::Rare(RareCmd::Use { action, with: Vec<(Holding, u32)> })
```

`next` elapses in work that can give something rare and in fights, never while an attempt only
restores. Its length is one draw of `rng.rarity`, made at the first step that needs one, so a world
that hasn't worked hashes as before. When it runs out the job under way is `lucky`; its completion
(or the kill) takes the flag, rolls the tier from `d[2]` (a kill from `rng.rarity`) and gives one unit
of the dearest `Drop` that came. `rarity` stands before `work` in `ORDER`: a job that ends on the
same step is the lucky one. Stopping or starting something else drops the flag.

Every picker (`Bank::pick_*`, `best_instances`, Auto-eat, the kitchen, upkeep, `SellBelow`) sees plain
things only; `Bank::plain` counts them. `Work.rare` holds the units the player picked, which
`plan_with` places first (`pass::places`); such work is an errand that ends at its first success.
`gives.rs` has one function a kind of thing, and `worth` for every price.

### 10.4 Body, food, Rested (`body.rs`, `buffs.rs`)

```rust
pub struct Body { pub wounds: Ql, pub heal: Countdown, pub meal: Option<Meal> /* with cooking: its food values, its time left */ }
pub struct LarderRules { pub allowed: BTreeSet<ItemId> }
pub struct Buff { pub left: Countdown, pub drains: Drain /* Always | WhileWorking */ }
pub struct Buffs { pub on: BTreeMap<BuffId, Buff>, pub rested: Steps, pub save_rested: bool }
```

There is no stamina, hunger or rest (ticket 0212): a meal only adds. The larder starts the next
allowed one when a meal ends (synchronously, invariant 3); its nourishment, from QL and complexity,
gives gain 1.0..1.1, and its four values are `Mods` (`food-and-cooking.md` §3). Meal talents (ours for Wurm's meal affinities): eating recipe
`r` adds a timed `+10% gain` buff to `skills[mix64(seed ^ r) % trainable]`, shown "???" until eaten.
Rested (ours for the sleep bonus): x1.5 gain, drains while working unless `save_rested`.

### 10.5 Combat (`combat/`)

```rust
pub struct Fight { pub area: AreaId, pub pick: Option<CreatureId> /* None: any of the area's */, pub mode: FightMode,
                   pub swing: Countdown, pub foe: Option<Foe> /* None: waiting for the next */, pub between: Countdown }
                   // T47 adds stance, T24 auto_heal_below
pub struct Foe { pub creature: CreatureId, pub prefix: Option<PrefixId>, pub wounds: Ql, pub swing: Countdown }
pub enum FightMode { Normal }   // T24: Aggressive, Defensive (unlocks near weapon skill 50, Wurmpedia)
```

A swing is a skill check (§9.3) with the weapon skill (+ Fighting / divisor + mode +
stance on the weak zone) against the foe's defense; damage = weapon damage range x QL x Might x
mode, crit x1.6, less armour by kind. Trains the weapon skill, the
mode's sub-skill and Fighting (parent). The foe swings back against Finesse, defensive fighting,
shield and armour by zone, adding wounds. Thresholds: auto-heal (first aid with covers, later),
auto-flee at `tuning.combat.flee_at`. A kill rolls loot (`rng.loot`), drops a corpse instance;
auto-butcher queues a `Butcher` action, else a fixed raw drop. Death: `Activity::Dead { timer }`,
gear wear [D04]. Slice (0208): Normal mode, no armour slots, fixed raw drops, natural healing only.

As built in 0208: the fight's clocks run in the activity's slot (`work::HOOKS` hands a fight to
`combat::{next_due, elapse, fire}`); per firing the next foe comes, else the character swings (a
kill ends the foe's turn), then the foe swings and death (100 wounds) then the flee line are
checked. Natural healing is the body's `HOOKS`: a `Countdown` (an `Every` is never "due now" in
`advance_by`'s sense) that runs only while there are wounds. Until T18's `Mods`, combat folds its
own sources: prefix modifiers and characteristics' `per_point` (`Damage`, `Defense`). The
character's defense is `tuning.combat.defense + Fighting x fighting_defense` with those folds; a
swing trains the weapon's skill and `tuning/combat.ron`'s `fighting`. A loot roll's
prefix `loot_bonus` divides the `nothing` weight; `always` rows take their count from the first
roll's count draw. `combat::swing::{character, foe}` are the numbers the combat page shows.
`combat::bench_fight` is the bench's day of combat.

As built in 0219: `gear::{weapon, shield}` say what each hand uses (what is worn in `main_hand` or
`off_hand`, else the best owned). The foe's swing carries the shield's `block` chance
(`tuning.combat.block` by the effective skill with it) and takes it from `d[3]`, so the draws a swing
takes are as before; a block awards the shield's skill `block_gain`.

### 10.6 Projects, loads, errands, records (ticket 0309) and the systems to come

- **Projects** (`projects.rs`, content `projects`): parts with pieces and what each takes; an
  action `(kind: Build, project: "shed")` sets one piece a success, and a miss uses nothing. Built:
  its `slots` join the bank, its `mods` count `quality / 10` times.
- **Stations** are projects with `station: (of: "kiln", grade: 2, rooms: 1, room: 80)`. Work asks
  for `kiln`; the highest grade built stands, and its `mods` count `5 + quality / 20` times.
- **Loads**: an action `(kind: Burn, station: "kiln")` is put in a room by `ProjectCmd::Load`
  and is done after its own `time`, whatever the character does. A miss is half as good, a full bank
  waits, and the same work is loaded again, as much as fits, unless the player says no.
- **Where work is done** (`fires.rs`, ticket 0336): `fires::at` is the station that serves an action:
  a built one whose `serves` has its skill (and `serves_tab`, if any, its tab), else the one it
  names. Its grade's `helps` count for the work at it alone, through `mods::for_work`, as its fire's heat does.
- **Fires**: `ProjectCmd::Feed` picks a fuel (an item's `fuel: (heat, burns)`, or the plain numbers of
  `tuning/fires.ron` for the tag of fuels). `fires::stoke` lights the next unit as an attempt starts,
  and `projects`' `elapse` burns it down while the character works there: no event of its own, so no
  attempt changes its length under way. A station that `needs_fire` (the forge) lets no work start without
  one: `fires::feeding` is what burns next (the fuel picked, else the plainest of `basic`, any log), it is in
  the plan (`Plan.fuel`, `Refusal::NoFuel`) and in the forecast of when work ends, and `StopReason::OutOfFuel`
  stops it. Work whose recipe or steps take fuel needs none of it (`fires::must`). The line and the window are
  `pages/fuel.rs`.
- **Errands** (`work::errand`): work started `Until::Due` goes back to what it took the place of,
  another errand too (`World::waiting`, the next first). `work::halt` is the one place where work
  ends: the first of what waits that can go on does, and with none an `Event::Stopped` says why.
  One attempt is all of it; `Build` goes on to its end, and `Tend` until its plan is refused with
  `refused.nothing_due`.
- **Back to gathering** (ticket 0741): `World.gathering` is the action of the last gathering
  (`ActionDef::gathers`: no input it needs, no store of its own) a command put something else in the place of
  (`Sim::run`). Where a firing in the time loop, or a command that isn't a stop, leaves a busy
  character idle, `work::ended` begins it again with no end and says `Event::WentBack`. No system
  asks for it, so a new kind of work follows the rule by itself; the test over the whole content is
  `crates/game/tests/ends.rs`. A death for good has it wait in `World.back`. `work::then` is what the
  screens say goes on.
- **Inputs that only speed gathering up** (`without: "2"` in its row, `ActionDef::without`: bait): with too
  few, or while `Work::without` is set, `Sim::plan` takes none and an attempt is that many times as long.
  An attempt begun without sets the flag, so what comes in later is not used until a new
  `Command::Start`; `World.gathering` is begun with it set. `work::ends` tells when they run out, with `goes_on`.
- **At home** (`home.rs`): an item's `home: (spot, mods, holds)`. Of a spot the best thing owned counts;
  eight chests do. Its `mods` count `home::times`: `quality / 10`, and 1, 2 or 3 more by its rarity (`tuning/rarity`'s
  `home`). A stack counts as one thing, by its best unit (§10.1), and adds no slots; `SellBelow` leaves that unit. `Bank::room` is the slots and what they hold.
- **How long a meal lasts** (`body::lasts`): the food's time or a rare meal's, times `mods::lasts` for a
  dish or a drink (`Target::Lasts`). Eating and every page ask it; a meal under way keeps its `Countdown`.
- **What adds to the skill gained** (`fed.rs`): `parts` names the sources of `body::gain_mults`, and the
  rest it can't name, so that they always come to the whole.
- **Lessons** (`lessons.rs`, ticket 0698): a shop with `lessons` gets an offer for each skill that rises, made when
  the content is built. `gain::raise` alone pays them, for every way a skill rises, with `lessons::more`: it goes by
  the points there were, so the smallest gains lose nothing to rounding. `Plan.gain` is without them, what is
  told an hour with them. State: `World.lessons.learned` by skill, not by the shop's places.
- **Worn things** (`gear.rs`): `worn_mods` counts each as its `counts` says, and `armour` is the
  share of a blow the six body slots take, at most 60%.
- **Records** (`records.rs`): `got`, `killed`, `did`; for diaries to come (ticket 0779) also `opened` and
  `followed` by casket, `upgraded` by item, and the deeds `WON_HURT`, `GROVE_FELLED` and `BORN`.
- **Roads** (`roads.rs`, content `roads`, ticket 0227): a road has grades, each with stretches and the
  `Build` action that lays it. A success lays `load x (1 + quality / 100)` hundredths of a yard; each
  `length` of it is a stretch, which counts the road's `gives` once in `mods::lasting`. State:
  `World.roads.laid`, `(stretches, part)` a road. When a grade ends or its
  material does, work `Until::Forever` goes on with another road (`roads::go_on`). `roads::forecast` is what the page says a stretch still takes.
- **Pets** (`pets.rs`, content `pets`, ticket 0235): `worked` time by skill, kept by the clock from
  `at_work` (an exhaustive `match` on the activity). A pet's hour is `PetsTuning::due` of one draw from
  `SimRng::stream(seed, "pet.<skill>")`, never stored; `next_due` is what is left to it. What came is a
  source of `lasting`.

Tracks, tales, the medicine bag, veins, ghosts and the shelf
are stubs with a file, a place in the world and a clock where they need one. Each
runs beside the main activity in the one loop.

- **Great beasts** (`hunt/uniques.rs`, areas' `beasts`, ticket 0333): one is `here` or the next has a
  moment to come (`next_at`), both compared with `World.now`, so nothing elapses. A wait not drawn yet and a fight
  an older save has with one that isn't here are due at once. The wait and the choice of visit `n` are
  two draws from `SimRng::stream(seed, "beast.<n>")`. `hunt::hurt` notes a beast's wounds when it strikes, never
  when it is struck.
- **Draughts** (`draughts.rs`, items' `draught`, ticket 0395): the one at work is in `World.buffs`, a source of
  `lasting`, and its `Countdown` moves only while `pets::at_work` is its skill. A wishbone (`rarity::pass`, known by its tag)
  raises an instance's tier up to the tuning's `raise_to`.

**The ranch** (`ranch/`) keeps no clock for what fills up: a pen has the moment it was last settled, its
trough and each store as they were then, and `herd` works out what they are now from `world.now`. The sums
are of whole steps, so settling at any moment, or at none, comes to the same. Its clocks are the next birth
or arrival with room for it, and the strike of the beast beside the character, which runs while a foe
stands. Its luck is a stream of its own, made at the first draw. An action's `herd` says which animals it
needs, what it brings in and which it looks after; the rounds are an errand (`Until::Due`). A whole set of
coats (`ranch/coats.rs`) is a source of `lasting`, read from the herd book; its targets `Gives` and `Strikes`
name one kind and are written by a species' `set` alone.

**The grove** (`grove.rs`) has no clock: a tree's age is `world.now` less when it was planted, so live,
away and any split of the time are one world. A wood is a `Grow` row, never started; the round is a
`Tend` action whose plan is the first thing due. **Shots** (`combat/volley.rs`): while a foe is on its
way neither side swings and the bow is drawn; a world without a bow and arrows draws no luck for it.

### 10.7 Away run and report (`away.rs`)

```rust
pub struct AwayRun { pub total: Steps, pub left: Steps, pub beyond_cap: Steps, pub report: AwayReport }
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwayReport {
    pub credited: Steps, pub beyond_cap: Steps, pub rested_gained: Steps,
    pub activity_at_start: Option<ActionId>,        // of work that only restores a thing, what it goes back to
    pub stopped: Option<(StopReason, Steps /* when, from the start */)>,
    pub skills: BTreeMap<SkillId, (Pts, Pts)>, pub chars: BTreeMap<CharId, (Pts, Pts)>,
    pub got: BTreeMap<StackKey, (u64, u64 /* ql_sum */)>, pub used: BTreeMap<StackKey, u64>,
    pub completions: u64, pub made: u64, pub upgraded: BTreeMap<InstanceId, (Ql, Ql)>, pub restored: BTreeMap<InstanceId, Ql>, pub eaten: BTreeMap<ItemId, u32>,
    pub kills: BTreeMap<CreatureId, u32>, pub deaths: u32, pub rarities: [u32; 3], pub coins: i64,
    pub from: Steps /* World.now at Away */, pub at: Steps /* the latest events' time (Sink::now) */,
}
```

---

## 11. The RON content schema

### 11.1 Files and merging

```
crates/game/files/content/            public stand-ins (CI, forks, Dependabot PRs build on them)
  tree/{chars,groups,pages,skills}.ron      the whole roster: 46 skills and 7 characteristics
  materials.ron
  items/<family>.ron
  actions/<page>.ron                        one file per sidebar page: content tickets don't collide
  improve.ron  loot/<area>.ron  creatures/<area>.ron  shops.ron  projects.ron  tracks.ron
  tuning/<system>.ron
  renames.ron
  text/en/<area>.ron                        content display text (the short path reads only en.ron)
private/files/content/                same paths replace the stand-ins whole; new paths add
```

Every file is a `Pack` (`#[serde(deny_unknown_fields)]`, every field optional):

```rust
pub struct Pack {
    pub chars: Option<Vec<RawChar>>, pub groups: Option<Vec<RawGroup>>, pub pages: Option<Vec<RawPage>>,
    pub skills: Option<Vec<RawSkill>>, pub materials: Option<Vec<RawMaterial>>, pub items: Option<Vec<RawItem>>,
    pub actions: Option<Vec<RawAction>>, pub improve: Option<Vec<RawImprove>>, pub loot: Option<Vec<RawLoot>>,
    pub creatures: Option<Vec<RawCreature>>, pub areas: Option<Vec<RawArea>>, pub prefixes: Option<Vec<RawPrefix>>,
    pub shops: Option<Vec<RawShop>>, pub projects: Option<Vec<RawProject>>, pub tracks: Option<Vec<RawTrack>>,
    pub crops: Option<Vec<RawCrop>>, pub species: Option<Vec<RawSpecies>>, pub recipes: Option<Vec<RawRecipe>>,
    pub enchants: Option<Vec<RawEnchant>>, pub buffs: Option<Vec<RawBuff>>,
    pub tuning: Option<Vec<RawTuning>>,            // enum: Core(..) | Body(..) | Rarity(..) | Combat(..) | ...
    pub renames: Option<Vec<RawRename>>,           // (kind: Item, from: "old", to: "new")
    pub text: Option<BTreeMap<String, String>>,
}
```

Files merge in sorted path order. A duplicate id within a kind is an error. Text keys are derived:
`skill.<id>`, `item.<id>`, `item.<id>.about`, `action.<id>`, `page.<id>`, `group.<id>`,
`char.<id>`, `material.<id>`, `creature.<id>`, `area.<id>`, `project.<id>`, `track.<id>.<option>`.

### 11.2 Examples

```ron
// tree/chars.ron  (labels ours: the Wurm set is renamed; roster.md §2)
(chars: [
    (id: "might",      group: "brawn",  start: "10", base: "10", per_point: [(target: Damage, op: Pct("0.5%"))]),
    (id: "endurance",  group: "brawn",  start: "10", base: "10", per_point: [(target: OfflineCap, op: Add("15m"))]),
    (id: "finesse",    group: "wits",   start: "10", base: "10", per_point: [(target: Defense, op: Add("0.1"))]),
    (id: "reason",     group: "wits",   start: "10", base: "10", per_point: [(target: Chance(Kind(Make)), op: Add("0.002")), (target: Chance(Kind(Improve)), op: Add("0.002"))]),
    (id: "quickness",  group: "wits",   start: "10", base: "10", per_point: [(target: Speed(All), op: Pct("-0.2%"))]),
    (id: "resolve",    group: "spirit", start: "10", base: "10", per_point: []),
    (id: "attunement", group: "spirit", start: "10", base: "10", per_point: [(target: FavorMax, op: Pct("1%"))]),
])

// tree/pages.ron  (roster.md §3: 30 pages in 8 groups)
(pages: [
    (id: "woodcutting", group: "gathering", layout: Cards, hosts: ["woodcutting", "forestry"], icon: "page_woodcutting", sort: 10,
     tabs: [(id: "fell", skills: ["woodcutting"]), (id: "grove", skills: ["forestry"])]),
    (id: "smithing", group: "crafting", layout: Workbench, icon: "page_smithing", sort: 140,
     hosts: ["smithing", "blacksmithing", "weaponsmithing", "armoursmithing", "jewelry_making"],
     tabs: [(id: "smelt", skills: ["smithing"]), (id: "blacksmithing", skills: ["blacksmithing"]),
            (id: "improve", kinds: [Improve])]),
])

// tree/skills.ron  (every roster id; `phase` gates actions, never ids)
(skills: [
    (id: "woodcutting", kind: Main, chars: [("might", "2%"), ("quickness", "1%")], page: "woodcutting", icon: "skill_woodcutting", phase: 0),
    (id: "smithing", kind: Main, chars: [("resolve", "2%"), ("might", "1%")], page: "smithing", icon: "skill_smithing", phase: 0),
    (id: "blacksmithing", kind: Main, parent: "smithing", parent_share: "20%", chars: [("might", "2%"), ("resolve", "1%")],
     page: "smithing", icon: "skill_blacksmithing", phase: 0),
    (id: "axes", kind: Combat, chars: [("might", "2%"), ("quickness", "1%")], page: "arms", icon: "skill_axes", phase: 0),
    (id: "lockpicking", kind: Main, parent: "thievery", fail_gain: "0", chars: [("finesse", "1%"), ("reason", "1%")],
     page: "thievery", icon: "skill_lockpicking", phase: 3),
])

// materials.ron  (high-tier metals are original names, private only)
(materials: [
    (id: "birch", class: Wood,  tier: 1, difficulty: "0",  improve_difficulty: "0",  value: "1.0", ink: "wood_pale"),
    (id: "oak",   class: Wood,  tier: 2, difficulty: "10", improve_difficulty: "5",  value: "1.4", ink: "wood_dark"),
    (id: "iron",  class: Metal, tier: 1, difficulty: "0",  improve_difficulty: "0",  value: "1.0", ink: "metal_iron"),
    (id: "copper",class: Metal, tier: 1, difficulty: "5",  improve_difficulty: "0",  value: "1.2", ink: "metal_copper"),
])

// items/wood.ron  (templates: one row per material; {M} = the material's display name)
(items: [
    (id: "log_{m}", over: ["birch", "oak"], stack: true, tags: ["log", "fuel"], material: "{m}",
     weight: "18kg", value: "2c", icon: "log"),
    (id: "plank_{m}", over: ["birch", "oak"], stack: true, tags: ["plank"], material: "{m}",
     weight: "3kg", value: "1c", icon: "plank"),
    (id: "shaft", stack: true, tags: ["shaft"], weight: "500g", value: "1c", icon: "shaft"),
],
 text: { "item.log_{m}": "{M} log", "item.plank_{m}": "{M} plank", "item.shaft": "Shaft" })

// items/tools.ron
(items: [
    (id: "hatchet", stack: false, tags: ["tool"], material: "iron", weight: "1.5kg", value: "1s 20c", icon: "hatchet",
     tool: (kind: "felling", skill: "axes"), improve: ("metal", "blacksmithing"),
     equip: (slot: "main_hand", weapon: (skill: "axes", damage: ("3", "7"), kind: Slash, swing: "2.8s"))),
    (id: "hatchet_head", stack: false, tags: ["tool_head"], material: "iron", weight: "1kg", value: "60c",
     icon: "hatchet_head"),
])

// actions/woodcutting.ron
(actions: [
    (id: "fell_{m}", over: ["birch", "oak"], skill: "woodcutting", kind: Gather, tab: "fell",
     time: "6s", min_time: "2.5s", difficulty: "{m.difficulty}", base_gain: "0.05",
     requires: [Skill("woodcutting", "{m.tier_req}")],
     tool: (kind: "felling", need: Required),
     outputs: [(item: "log_{m}", count: (1, 1))], source_cap: "40", extra: "woodland_finds",
     rarity: true),
])

// actions/carpentry.ron
(actions: [
    (id: "saw_plank_{m}", over: ["birch", "oak"], skill: "carpentry", kind: Make, tab: "carpentry",
     time: "4s", min_time: "1.5s", difficulty: "3", base_gain: "0.03",
     tool: (kind: "saw", need: Required),
     inputs: [Item(item: "log_{m}", count: 1)], outputs: [(item: "plank_{m}", count: (4, 4))]),
    (id: "carve_shaft", skill: "carpentry", kind: Make, time: "5s", min_time: "2s", difficulty: "5", base_gain: "0.03",
     tool: (kind: "carving_knife", need: Required),
     inputs: [Tag(tag: "log", count: 1)], outputs: [(item: "shaft", count: (2, 3))]),
])

// actions/smithing.ron  (the slice's forge is given by tuning.start, not built)
(actions: [
    (id: "smelt_{m}", over: ["iron", "copper"], skill: "smithing", kind: Make, tab: "smelt",
     time: "8s", min_time: "3s", difficulty: "{m.difficulty}", base_gain: "0.04", station: "forge",
     inputs: [Item(item: "ore_{m}", count: 1), Tag(tag: "fuel", count: 1)], outputs: [(item: "lump_{m}", count: (1, 1))], rarity: true),
    (id: "smith_hatchet_head", skill: "blacksmithing", kind: Make, tab: "blacksmithing",
     time: "12s", min_time: "4s", difficulty: "15", base_gain: "0.06", station: "forge",
     requires: [Skill("blacksmithing", "5")], tool: (kind: "hammer", need: Required),
     inputs: [Item(item: "lump_iron", count: 2)], outputs: [(item: "hatchet_head", count: (1, 1))], rarity: true),
    (id: "assemble_hatchet", skill: "blacksmithing", kind: Make, tab: "blacksmithing",
     time: "4s", min_time: "2s", difficulty: "3", base_gain: "0.02",
     inputs: [Item(item: "hatchet_head", count: 1), Item(item: "shaft", count: 1)], outputs: [(item: "hatchet", count: (1, 1))]),
    (id: "improve_metal", skill: "blacksmithing", kind: Improve, tab: "improve",
     time: "16s", min_time: "6s", difficulty: "0", base_gain: "0.06", station: "forge",
     requires: [Skill("blacksmithing", "5")], rarity: true),
])

// improve.ron  (our own steps: docs/design/quality.md §5)
(improve: [
    (id: "metal", restore: "lump", steps: [
        (id: "heat", uses: Material("fuel")), (id: "file", uses: Tool("file")),
        (id: "quench", uses: Material("grease")), (id: "temper", uses: Material("fuel")),
        (id: "polish", uses: Material("grit"))]),
    (id: "stone", restore: "stone"),       // only back to its best
])

// creatures/woodland.ron + loot/woodland.ron  (generic animals; Wurm-coined monsters are renamed)
(creatures: [
    (id: "large_rat",  wounds_max: "20", attack: "4",  defense: "3",  swing: "2.4s", damage: ("0.5", "2"), kind: Bite,
     loot: "small_beast", corpse: "corpse_small", respawn: "3s", prefixes: ["hardy", "sickly"], icon: "rat"),
    (id: "black_wolf", wounds_max: "70", attack: "18", defense: "14", swing: "2.2s", damage: ("2", "6"), kind: Bite,
     armour: {Crush: "5%"}, weak: High, loot: "canine", corpse: "corpse_canine", respawn: "4s",
     prefixes: ["hardy", "frenzied", "alpha"], icon: "wolf"),
],
 areas: [(id: "woodland_edge", foes: [("large_rat", 5), ("wild_boar", 3), ("black_wolf", 2), ("brown_bear", 1)], icon: "area_woodland")],
 prefixes: [(id: "hardy", weight: 20, mods: [(target: Defense, op: Pct("20%"))], loot_bonus: "1.1")])
(loot: [
    (id: "canine", rolls: 1, nothing: 50, entries: [(item: "meat_canine", weight: 40, count: (1, 2)), (item: "pelt", weight: 10, count: (1, 1))],
     always: [(item: "bone", weight: 1, count: (1, 1))]),
])

// shops.ron
(shops: [
    (id: "trader", offers: [
        (give: Item(item: "hatchet", ql: "20"), price: "1.50c"),
        (give: BankSlots(8), price: "20.00c", growth: "150%", limit: 20),
    ]),
])

// tuning/core.ron  (the game's own numbers; no private file replaces them today)
(tuning: [Core((
    success:       [("-40", "2%"), ("-20", "15%"), ("-10", "30%"), ("0", "50%"), ("10", "70%"), ("20", "85%"), ("40", "98%")],
    chance_factor: [("0%", "0.2"), ("50%", "1.0"), ("100%", "0.2")],
    headroom:      [("0", "1.0"), ("50", "0.5"), ("70", "0.25"), ("90", "0.06"), ("99", "0.01"), ("100", "0")],
    gain_cap: "1.0", clean_bonus: "1.25", wear_every: "10m", wear_share: "0.1%", offline_cap: "12h",
    // ... every CoreTuning field
))])

// renames.ron
(renames: [(kind: Item, from: "log_white_birch", to: "log_birch")])
```

Template rows carry `over: [materials]`; `{m}` is the material id, `{m.<field>}` a material value
(a `vars` map on the material for numbers like `tier_req`), `{M}` its display text. Expansion
runs before resolution; an error in an expanded row names the template's file and line and the
material.

### 11.3 Validation (`Content::build`, every problem collected)

1. Parse: unknown fields, a float, a bad decimal/duration/coin/weight, out of range, more digits
   than the scale.
2. Templates: an unknown material, a `{m.var}` the material lacks.
3. Ids: `[a-z0-9_]+`, unique per kind across all files and layers; at most 65,535 per kind.
4. References: every skill, char, group, page, item, tag (with at least one item), tool kind, slot,
   loot, creature, area, project, track, improve profile, prefix resolves.
5. Shapes: the skill tree and project parts have no cycle; curves strictly ascending (monotonic
   where declared); `min_time <= time`, both >= 1 step; `count.0 <= count.1`; a `Make` has inputs
   or a cost; loot weights not all zero; an `Improve` item names a profile.
6. Reachability (warnings on the public stand-ins, errors on a private build): every input item is
   an output of an action, a loot drop or a shop offer; every `Main` skill with `phase` <= the
   build's phase has an action; every page hosts at least one skill.
7. Text: every derived key exists in `Pack.text` after expansion; no text or id contains a
   `deny` term (Wurm's proper nouns, research §16) or the title.
8. Icons: every icon id has a glyph in `skin/glyphs.ron` (checked by the game, which owns skins).

---

## 12. The save format

```rust
// rules/src/save/mod.rs
pub const SAVE_VERSION: u32 = 3;
#[derive(Serialize, Deserialize)]
pub struct SaveFile {
    pub version: u32,
    pub made: Made,                    // engine stamp: game id + version + content fingerprint (recorded, not enforced)
    pub saved_at_ms: u64,              // wall time from the game's clock: never in World, never hashed
    pub newest_wall_ms: u64,           // the newest wall time the world was credited to
    pub hash: u64,                     // state_hash(world DTO) when written: a mismatch marks the save "edited"
    pub world: dto::WorldDto,          // every dense id replaced by its string id
    pub orphans: BTreeMap<String, String>,  // "kind:id" -> the RON of a row this content doesn't know
}
impl SaveFormat for SaveFile { const NAME: &'static str = "SaveFile"; const VERSION: u32 = SAVE_VERSION; }

pub struct SaveMeta { pub saved_at_ms: u64, pub newest_wall_ms: u64, pub orphans: BTreeMap<String, String> }
pub struct LoadNotes { pub orphaned: Vec<String>, pub renamed: Vec<(String, String)>, pub edited: bool, pub stopped: bool }
pub enum SaveError { Newer { version: u32 }, TooOld { version: u32 }, Unreadable(String) }

pub fn to_text(sim: &Sim, made: &Made, meta: &SaveMeta) -> String;           // compact RON
pub fn from_text(content: Arc<Content>, text: &str) -> Result<(Sim, SaveMeta, LoadNotes), SaveError>;
pub fn migrate(from: u32, value: ron::Value) -> Result<ron::Value, SaveError>;   // v -> v+1 steps, pure
pub trait SavePart { type Dto; fn to_dto(&self, &Content) -> Self::Dto; fn from_dto(Self::Dto, &mut Loader) -> Self; }
```

- Load: `SaveHeader::<SaveFile>` reads `version`; newer → refused untouched; older →
  `migrate` chain on `ron::Value`; then `WorldDto` → `World` through `Names` and `content.renames`;
  an unknown id goes to `orphans` (kept in `SaveMeta`, which the game hands back to the next save,
  so a content rollback restores it); a running action that no longer exists becomes `Idle`; a
  skill the save lacks starts at its `start`; `state_hash(world DTO) != hash` → `edited` (still
  loads; checked on saves of the current version only, as a migrated save's hash is of its old
  shape).
- The hash is of the saved `WorldDto`, not of `World`: dense ids move whenever content adds a row,
  which would mark every save edited after a content change.
- `WorldDto` stores raw integers (skills as micro-points), string-keyed maps, `Rngs` as they are,
  and **no enum variants** (a kind is a string: `"working"`, `"rare"`), so a save reads into a
  `ron::Value` and back without loss (`ron::Value` has no variants). Each system's state converts
  itself in its own file by implementing `save::SavePart`; a `Loader` carries the content, the
  notes, the orphans found and the instances loaded. A system with nothing to save yet adds its
  DTO field, with `#[serde(default)]`, when it has.
- `SAVE_VERSION` rises when a saved shape or meaning changes, including `ORDER` and the per-event
  draw counts. A `#[serde(default)]` field meaning "nothing yet" does not raise it; a golden
  fixture of the old version proves it. Version 3 (ticket 0719) has money at a hundredth and the bundles:
  the step from 2 divides the purse and an away report by a hundred, rounded up, once. Version 1 is frozen at the first playtest build Nick keeps;
  before that there is no compatibility.
- Golden fixtures: `crates/rules/tests/saves/v<N>_<what>.ron` (fresh, mid-gather, mid-away-run,
  in combat, priest, full bank), each loaded by every later build. Engine 2110's `Migrate` replaces
  the chain when it lands; the fixtures stay.
- Size: a late save (46 skills, 500 stacks, 100 instances, 300 familiarity rows) is ~60-120 KB
  compact RON, about a third of that packed; a test asserts a maxed fixture stays under 512 KB
  as it is stored, packed (`localStorage` is ~5 MB; ADR-0021).

Storage (engine `ProfileStore` through `ctx.storage`; keys `^[a-z0-9_-]{1,64}$`). `save_auto`,
`save_prev` and `save_kept` hold the text packed (ADR-0020, `session/pack.rs`):
`packed1:<check><body>`, the body raw deflate in base 85. Every reader takes a plain one too. The
save a player exports is plain, and `cargo run -p tarrowby-idle --example unpack -- <file>` writes a
stored one out plain.

| Key | Holds |
|---|---|
| `save_auto` | the live `SaveFile` |
| `save_prev` | the previous good save: at a session's first write, every 10 min of play and whenever it is missing, the save being replaced becomes it if it reads |
| `save_kept` | the last save replaced that this build couldn't read (a later version's, or a damaged one), as it was |
| `save_head` | plain: `SaveHead { version, saved_at_ms, played_steps, doing, edited, owner, run, page }` for the title's Continue row (`doing`: the action's id; the title writes the line). `owner` is the open window that has the save: another writes nothing (0241). `run` says how that world stands, played or left and how, and `page` what was shown: the next start logs a run that ended without closing (`session/run.rs`, 0655) |
| `screens` | the player's, for every world: notifications off, groups folded, less movement |

When it saves: every 20 s of play (counted in ticks), when an away run closes, after `Buy`,
`Sell` of a locked-worth stack, `Track(Choose)`, in the `on_system` hook on `Suspend`,
`QuitRequested`, `LowBattery`, and before pushing an engine screen. Export/import of the save
text through the engine's player files (3309) on the Settings page; the first web session shows
a one-line note that browsers may clear site data.

---

## 13. The game crate

### 13.1 Content into the game

```rust
// stages.rs
pub type Own = std::sync::Arc<rules::Content>;
pub fn own(bundle: &Bundle) -> Result<Own, Vec<ContentError>> { content_files::build(bundle).map(Arc::new) }
// content_files.rs: bundle.files_under("content") -> .ron paths -> bytes -> UTF-8 (a bad file is a ContentError)
//   -> rules::Content::build(&files); paths shown with bundle.display_path (private files marked)
```

`cargo shuyi check` lists content errors like any bad file. Hot reload (`run --watch`) rebuilds
`Own`; the Shell sees `!Arc::ptr_eq(&session.sim.content, &ctx.game.own)` and re-maps the live
world through `to_text` / `from_text` (same machinery as a load), so a designer edits
`tuning/core.ron` and the cards' chances move in the running game.

### 13.2 The wall clock (`clock.rs`): the one place the game reads time

```rust
pub trait WallClock: Send + Sync + std::fmt::Debug { fn now_ms(&self) -> u64; }
#[derive(Debug)] pub struct MiniquadClock;     // miniquad::date::now() (JS Date.now() on the web); the f64 lives only here
#[derive(Debug)] pub struct FixedClock(pub std::sync::atomic::AtomicU64);   // tests
static CLOCK: OnceLock<Box<dyn WallClock>> = OnceLock::new();
pub fn install(clock: Box<dyn WallClock>);     // game::run() installs MiniquadClock; the tools program never does
pub fn now_ms() -> Option<u64>;                // None: no clock (tools, Harness, play.ron) -> only ticks move time
```

AGENTS.md says only `shuyi-app` reads the clock, so `engine-notes.md` records this file and the
engine ticket (P1 + 2794) that replaces it.

### 13.3 `Session` (`session/mod.rs`)

```rust
pub struct Session {
    pub sim: Sim,
    pub ring: RecentLog,              // checkpoint text + commands since (Advance runs merged), rolled every 10 min
    meta: SaveMeta,                   // wall times (newest_wall_ms) and orphans for the next save
    last_wall_ms: Option<u64>,
    owed: i64,                        // owed time in 1/60 ms (a step is 1000), signed so frame jitter cancels; floor -1 s
    held_steps: u64,                  // live ticks held while an away run is open
    since_save: u32, since_prev: u64, // ticks since the last autosave / save_prev rotation
    pub last_report: Option<AwayReport>,
}
pub struct FrameOut { pub events: Vec<Event>, pub away_over: Option<AwayReport>, pub save_now: bool, pub catching_up: Option<(u64, u64)> }
impl Session {
    pub fn new_game(content: Arc<Content>, seed: u64) -> Session;
    pub fn load(content: Arc<Content>, text: &str, now_ms: Option<u64>) -> Result<(Session, LoadNotes), SaveError>;   // sends Away for the gap
    /// Once per frame: wall-clock gap -> owed time; an open run gets one CatchUp slice sized to the
    /// work budget; else Advance { ticks + owed whole steps }; autosave timer.
    pub fn frame(&mut self, ticks: u32, now_ms: Option<u64>) -> FrameOut;
    pub fn apply(&mut self, cmd: &Command) -> Result<Vec<Event>, Refusal>;  // also appends to the ring
    pub fn save_text(&self, now_ms: Option<u64>) -> String;
    pub fn prepare_save(&mut self, now_ms: Option<u64>) -> saves::Write;   // text, head, rotate; restarts the timer
    pub fn reload(&mut self, content: Arc<Content>) -> Result<LoadNotes, SaveError>;
}
pub const SLICE_STEPS: u32 = 36_000;   // 10 simulated minutes per CatchUp; the frame takes slices until ~8 ms are used
```

### 13.4 `Shell` (`shell/mod.rs`): the one root screen while a world is loaded

```rust
pub struct Shell { session: Session, ui: UiState, view: ShellView, skin: Box<dyn Skin> }
impl Screen<Data> for Shell {
    fn name(&self) -> &'static str { "shell" }
    fn actions(&self) -> Option<Vec<Action>>;         // Some(vec![]): the shell reacts to the pointer only (ADR-0011)
    fn update(&mut self, ctx: &mut Ctx<Data>, input: &FrameInput<Action>) -> Transition<Data>;
    //   1. content reload check  2. session.frame(ticks, clock::now_ms())  3. events -> toasts/floaters/log
    //   4. view = build(&session.sim, &ui, &text)   5. intents = input(&view, &mut ui, input)
    //   6. intents -> session.apply / page change / modal / Push(shell::pause::PauseMenu) after an autosave
    fn draw(&self, ctx: &Ctx<Data>, buf: &mut GlyphBuffer);   // skin.paint(&self.view, &layout, ctx, buf)
    fn state_hash(&self) -> Option<StateHash>;        // the world's hash, for the frame hash and replays
}
```

`stages::tools()` adds `.with_scene::<Shell, ShellView>("idle shell", |s| (String::new(), s.view.clone()))`
so `play.ron` reads `/scene/data/...`. Cheat channels (tools builds only), read through
`ctx.debug_view.on()` (explicit ids only, never `all`): `cheat_away_1h`, `cheat_kit_slice`
(grants the slice's tools and inputs), `cheat_skill_50`, `cheat_sell_tools`, `cheat_feast`, `cheat_rested`; and `click_<widget>_<item>` (clicks parted by
`__`, one a frame: `click_sidebar_bank__right_slot_0`), until scripts can click (engine 3472).

### 13.5 Console and layout

```rust
// lib.rs
pub const CONSOLE: ConsoleSpec = ConsoleSpec::text(160, 45);   // 8 x 16 cells: 1280 x 720
// shuyi.ron targets: "desktop"/"web": (frame: (1280, 720), scale: fit, text_px: 16)
// font: files-src/ter-u16n.bdf baked by `cargo shuyi font-atlas`
```

`required_glyphs` stays inside Terminus's repertoire (ASCII, box drawing, blocks, arrows already
listed); star ratings, locks and badges are pixel pips and `Overlay`s, never glyphs the atlas
lacks. The first plan, 960×540 at 6×12 cells, waits for ticket 0003's answer: the layout reads the
buffer's size, so it is this line, the targets and the font.

```rust
// shell/layout.rs (integer; named so engine 2329 can replace it)
pub enum Size { Cells(i32), Fill }
pub struct Region { pub cells: Rect }
impl Region { pub fn px(&self) -> PxRect; pub fn split_rows(&self, s: &[Size]) -> Vec<Region>;
              pub fn split_cols(&self, s: &[Size]) -> Vec<Region>; pub fn inset(&self, n: i32) -> Region; }
pub struct ShellLayout { pub header: Region, pub sidebar: Region, pub page: Region, pub hint: Region, pub toasts: Region, pub modal: Region }
impl ShellLayout { pub fn of(buf: &GlyphBuffer) -> ShellLayout; }   // from buf.width()/height(), never constants
```

```
col 0                 28                                                                    160
row 0  ┌ SIDEBAR ─────┬ HEADER  icon + name · 43.271654 (dim decimals) · coins · bank 54/80 [Menu]┐
row 1  │ {game}       │ ► Felling birch ▓▓▓▓▓▓░░ 4.2s · meal 32m · rested ▬                      │
row 2  │ ▼ GATHERING  ├────────────────────────────────────────────────────────────────────┤
row 3  │  Woodcutting 12│ PAGE  132 x 41 cells: page header (4 rows), tab row (1), body        │
 ...   │  Mining       4│      Cards: up to 4 tall, else rows of low · Workbench: list | detail    │
       │ ▼ CRAFTING   │                                                  ┌ toasts ──────────┐ │
row 40 │ Bank, Pantry…│                                                  │ +7 birch log 31.2│ │
row 41 │ Brawn  20.41 │                                                  └──────────────────┘ │
row 44 └ Craft/ Spirit┴ HINT  click to start or stop · right-click an item for its menu ──────┘
```

- Sidebar (28 cols): groups as folding headers (our labels and order, roster §3); a page has a
  row unless nothing in the content is behind it (`view/sidebar.rs` `Standing`: open, locked, empty);
  a locked one has a padlock and the body of `pages/closed.rs`, which reads what opens it from the
  content (ticket 0424); a group of locked pages alone is folded at first; the row shows the
  page's lead skill whole number and a 1 px `Overlay` bar for its fractional part; fixed rows
  Bank, Pantry, Shop, Homestead, Collection, Log, Settings (Character is the content's
  page in its group, always open, as are Gear and the skill sheets; the combat page opens once an area
  can be entered); footer: Brawn/Craft/Spirit with 2 decimals.
  A `ScrollView` window, the wheel and a scroll bar (`shell/scroll.rs`: arrows, a track and a thumb to drag).
- Header (4 rows, `layout.rs` `HEADER_ROWS`): the **active strip** (visible on every page): action,
  pixel progress bar, Stop; the meal, Rested, coins, bank slots; later favor
  when a follower. The page's title and its skill with 6 decimals are in the page's head; the **Menu** button (autosave, then the game's menu, `shell/pause.rs`).
- Hint row: what a click does on the hit under the pointer, in words; it names no key (ADR-0011).
  *Superseded 2026-12-20:* "Help row: keys named through `{Action}` spans, never literal."
- Modals: a centred framed box over the dimmed page area; sidebar and header stay live.

### 13.6 Views, pages and skins

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ShellView { pub sidebar: SidebarView, pub header: HeaderView, pub page: PageView, pub scroll: ScrollView /* the page's list */, pub hint: String,
                       pub toasts: Vec<ToastView>, pub floaters: Vec<FloaterView>, pub modal: Option<ModalView>,
                       pub hover: Option<HoverRef> }
pub struct ScrollView { pub first: u16, pub shown: u16, pub of: u16 }   // view/scroll.rs: the window and its thumb
pub struct HoverRef { pub widget: u16, pub item: u32 }                 // the hit under the pointer, lit last by the skin
pub enum PageView { Cards(CardsView), Workbench(WorkbenchView), Sheet(SheetView), Combat(Box<CombatView>), Bank(Box<BankView>),
                    Shop(ShopView), Homestead(HomesteadView), Plots(PlotsView), Pens(PensView), Shrine(ShrineView),
                    Meditation(MeditationView), Kitchen(KitchenView), Character(CharacterView), Log(LogView),
                    Settings(SettingsView), Almanac(AlmanacView) }
pub struct IconRef { pub id: String, pub ink: Option<String> }        // the skin decides glyph or sprite
pub struct Level { pub whole: u8, pub micro: u32 }
// pages/mod.rs: one attempt's numbers, each from Sim::plan (0404), shared by cards and recipe details
pub struct PlanView { pub chance_ppb: u32, pub chance_pct_tenths: u16, pub chance: String, pub stars: u8,
                      pub steps: u32, pub seconds_tenths: u32, pub time: String, pub ql: Option<(u32, u32)>,
                      pub ql_text: String, pub ql_span: String, pub gain_per_hour: String, pub gain: String,
                      pub made_per_hour: String, pub made: String, pub takes: Vec<StackChip>,
                      pub tool: Option<ToolChip>, pub tool_band: u8, pub familiarity: FamiliarityView }
pub struct PlanLabels { pub chance: String, pub quality: String, pub time: String, pub made: String, pub gain: String }
pub struct FamiliarityView { pub level: Level, pub done: u32, pub text: String }
pub struct CardView { #[serde(skip)] pub id: u16, pub action: String, pub name: String, pub icon: IconRef,
                      pub locked: Option<String>, pub toward: Option<(u32, u32)> /* the skill, and what it needs */,
                      pub plan: PlanView, pub progress: Option<(u32, u32)>,
                      pub active: bool, pub new: bool /* never done yet */ }
pub struct CardsView { pub tabs: Vec<TabView>, pub tab: u8, pub cards: Vec<CardView>,
                       pub labels: PlanLabels, pub page: String }
pub struct WorkbenchView { pub tabs: Vec<TabView>, pub tab: u8,
                           pub count: u16, pub first: u16, pub recipes: Vec<RecipeRow>, // a long list's rows on screen (0412)
                           pub selected: Option<u16>, pub filters: Option<Box<FiltersView>>, pub detail: Option<Box<RecipeDetail>>,
                           pub labels: PlanLabels, pub takes: String, pub bounds: String }
pub struct RecipeDetail { #[serde(skip)] pub id: u16, pub action: String, pub name: String, pub icon: IconRef,
                          pub bounds: Vec<BoundView>,   // what sets the quality: skill cap · inputs · tool
                          pub plan: PlanView, pub inputs: Vec<InputLine>,
                          pub toward: Option<(u32, u32)>,
                          pub station: Option<String>, pub makes: Vec<String>, pub locked: Option<String>,
                          pub button: ButtonView /* Start/Stop under the bar */, pub progress: Option<(u32, u32)>,
                          pub active: bool }
pub struct TabView { pub id: String, pub label: String, pub current: bool }
pub struct BankView { pub search: String, pub tabs: Vec<TabView>, pub tab: u8, pub slots: Vec<SlotView>, pub cols: u8,
                      pub used: (u16, u16), pub value: String, pub detail: Option<ItemDetailView> }
pub struct SlotView { pub holding: Holding, pub item: String, pub item_id: ItemId, pub icon: IconRef, pub count: String,
                      pub ql: String, pub ql_raw: u32, pub ql_band: u8, pub rarity: u8,
                      pub marks: Vec<SlotMark> /* Locked, New, Selected */ }
// 0406 (pages/bank.rs, pages/shop.rs): BankView also has `searching`, `rows` shown, `used_text` and `menu` (the item
// menu, drawn by the bank's painter beside its slot); ShopView { tabs, tab, offers, coins, pick } has its quantity
// picker (x1, x10, x100, Max, Buy, Cancel). Both pages draw their own pop-ups (engine P14) until the modal layer
// of 0405 takes them.
// ticket 0756 (pages/bank_hold.rs): BankView has `hold_button` while something is in the hold, and `hold` while the
// page shows it: `slots`, `picked` and `used` are the hold's then.
// ticket 0405: the frame's parts once, the body by kind (view/overlay.rs)
pub struct ModalView { pub title: String, pub close: Option<String> /* None: the catch-up bar, which no click closes */,
                       pub buttons: Vec<ButtonView>, pub scroll: ScrollView, pub body: ModalBody }
pub enum ModalBody { CatchingUp(CatchingUpView /* done, total, note */), Away(AwayView), Confirm(ConfirmView),
                     Quantity(QuantityView), StorageFull(Vec<String>) }
```

Every page file: `pub fn build(sim: &Sim, ui: &UiState, text: &Text) -> XView` (pure, tested) and
`pub fn input(view: &XView, ui: &mut UiState, input: &FrameInput<Action>) -> Vec<Intent>`, which reads
`input.pointer()` only (ADR-0011). *Superseded 2026-12-20:* `ShellView`'s `help: Vec<HelpSpan>` and
`focus: FocusView` (the help row naming keys and the keyboard focus); `hint` and `hover` replace them.

```rust
pub enum Intent { Run(Command), Open(PageRef), Tab(u8), Select(SelectRef), Modal(ModalOpen), Close, Pause,
                  Fold(String) /* a sidebar group, by id */, Export, Import /* the save as a file (0407) */,
                  SwitchToast(ToastKind) /* (0407) */, Fullscreen(bool), Volume(usize, u8) /* the engine's settings (0408) */ }
pub trait Skin {
    fn paint(&self, v: &ShellView, l: &ShellLayout, ctx: &Ctx<Data>, buf: &mut GlyphBuffer);
    fn icon(&self, icon: &IconRef, at: PxRect, ctx: &Ctx<Data>, buf: &mut GlyphBuffer);
    fn frame(&self, kind: FrameKind, r: &Region, ctx: &Ctx<Data>, buf: &mut GlyphBuffer);
    fn bar(&self, at: PxRect, filled: u32, of: u32, ink: Ink, ctx: &Ctx<Data>, buf: &mut GlyphBuffer);
}
pub struct GlyphSkin { glyphs: BTreeMap<String, (char, String /* palette role */)> }   // files/skin/glyphs.ron
pub struct PictureSkin { glyph: GlyphSkin, icons: BTreeMap<String, (ImageId, PxRect)> } // private files/skin/icons.ron
```

- Look: our own (moss, bark, iron, parchment, ash, ochre palette roles; square frames; QL bands
  grey < 20, green 20-40, blue 40-60, purple 60-80, orange 80-95, gold 95+, always with the
  number in the detail so colour is never the only cue). No `N / 99` pill, no rounded cards, no
  pool bar, no Requires/Produces/Grants triptych.
- **The skin of a screen** is `skin::of(&ctx.game)` (0503): `skin::chosen` of the data's files, kept while its
  content is the same. The painters (`skin/glyph/*.rs`) lay a view out for either skin; where there is room
  they ask `icon_over`, which gives a picture its largest whole zoom (a bank slot 48, a shop's offer 32, a
  picked item 96, a fighter 160). A card's place is `Art::card` of its action (`skin/cards.ron`, private), else
  a stretch of its page's band; what moves on it is `skin/glyph/live.rs`. `Region::framed` is what a frame leaves
  free. A modal darkens the page with `GlyphBuffer::fade`, pictures too, before the sidebar and the header
  are painted. `scripts/gallery.sh <folder>` draws every page and state to look at.
- Painters record every hit: `buf.hit(px, WidgetKey(K), item)` with
  `SIDEBAR=1, TAB=2, CARD=3, RECIPE=4, SLOT=5, BUTTON=6, OFFER=7, MODAL=8, TOAST=9, CREATURE=10, HEADER=11`
  (`HEADER` includes the Menu button), `SCROLL=12` (a scroll bar's arrows and track). Every control has a hit:
  the hits are the only way in.

### 13.7 Input

Mouse only (Nick, ticket 0010; [ADR-0011](adr/0011-mouse-only-no-keyboard-shortcuts.md)).

```rust
// stages.rs: only the six UiActions the engine's own screens require, with the keymap's defaults
pub use shuyi::prelude::UiAction as Action;
// lib.rs: .no_controller(): no button does anything
// Shell::actions() -> Some(vec![]): the shell reacts to no action, only to the pointer, which each
// screen reads through its gate (pointing.rs, ADR-0017): self.gate.pass(input.pointer(), input.ticks())
```

| Do | Mouse |
|---|---|
| Open a page | click a sidebar row |
| Start/stop | click a card or Start |
| Bank select / sell / bulk | click / Sell one / Sell all, or Turn into bundle for what brings less than a copper (`pages/bundles.rs`: the questions; a slot of bundles sells or breaks up) (the detail's buttons or the item menu; shift-click waits for the engine, `engine-notes.md`) |
| Item menu | right-click (any other mouse button's press) |
| Scroll | wheel over a list or grid, or its scroll bar: an arrow, the track, or drag the thumb |
| Close / back | click outside, or the close mark |
| Menu: settings, save, back to the title, quit | the header's Menu button: autosave, then the game's menu (`shell/pause.rs`) |

Hover highlights the hit under the pointer. A modal takes the pointer first; a click outside closes
it. The hint row says what a click there does (`shell/hint.rs`). Typing goes only to a text box (bank search, a
name).

*Superseded 2026-12-20:* the long-form `Action` (`NextRegion`, `PrevRegion`, `NextTab`, `PrevTab`,
`Toggle`, `ItemMenu`, `Bulk`, `Search`, `Go*`), `Focus { Sidebar, Tabs, Body, Detail, Modal }`, the
table's Keys column, and top-level `Cancel` opening the pause menu.

### 13.8 Title, toasts, the away card

- Title: Continue (when there is a save, readable or not, with `save_head`'s line), New game (seed from the clock,
  or fixed under tools; over a save it asks first, its answers to click), Quit where `ctx.platform.can_quit()`. No Options row: the engine's Options screen is left only by a key; volume and fullscreen are on the Settings page. Its text writes `{game}`.
- Toasts: merged by key within 60 frames ("+7 birch log QL 31.2"), life 180 frames (600 for Rare,
  CantRestore), at most 2 shown (`MAX_TOASTS`), each kind can be turned off; floaters "+0.022230" rise over the active card.
  Ages count ticks (a look, not a rule).
- Away card (our title, "While you were away"): during catch-up a bar (`done / total`); after, the
  report: time away and simulated, what ran and when/why it stopped, per-skill before→after with
  decimals and whole points crossed, items in/out with average QL, food eaten, kills, deaths,
  what was found rare, Rested earned; Continue. Shown for gaps ≥ 5 min; shorter ones are a toast.
- As built (ticket 0405): toast kinds `Got`, `Level`, `Coins`, `Rare`, `Stopped`, `Refused`,
  `Away` (`view/overlay.rs`); skill gains are floaters only, rising over the page's corner above the
  toasts until the cards' painter anchors them over the active card. A click on a toast dismisses
  it. A modal's hits are `MODAL` items: its buttons by index, `hit::BOX`, `hit::OUTSIDE` (the
  dimmed page) and `hit::CLOSE`; a click outside (the page, the sidebar, the header) closes it and
  still reaches the sidebar. The log page lists the log's last 100 lines. Quantity's count is for a
  `QuantityFor` (`Start(action)` now: do it N times; 0406 adds the bank's).

### 13.9 Pages (roster.md §3 plus fixed pages)

| Page | Group | Layout | Hosts (tabs) | First in |
|---|---|---|---|---|
| Woodcutting | Gathering | Cards | woodcutting (Fell), forestry (Forestry, Grove) | M1 |
| Mining | Gathering | Cards, Rock on Veins | mining (Veins), prospecting (Prospect) | M1 |
| Digging | Gathering | Cards, Treasure on its tab | digging | M2 |
| Fishing | Gathering | Cards | fishing (Waters) | M2 |
| Foraging | Gathering | Cards | foraging (Forage, Herbs) | M2 |
| Archaeology | Gathering | Cards | archaeology, restoration | M2 |
| Tracking | Gathering | Cards | tracking (trails, tickets 0784 and 0785) | M2 |
| Roadbuilding | Gathering | Cards for now | roadbuilding (ticket 0227) | M2 |
| Firemaking | Refining | Workbench | firemaking | M2 |
| Masonry | Refining | Workbench | masonry (Stations, Masonry, Stone cutting) | M2 |
| Pottery | Refining | Workbench | pottery (Shape, Fire) | M2 |
| Carpentry | Crafting | Workbench | carpentry, boatbuilding (Carpentry, Joinery, Boatbuilding, Upgrade) | M1 (carpentry) |
| Bowcraft | Crafting | Workbench | bowcraft | M2 |
| Smithing | Crafting | Workbench | smithing, blacksmithing, weaponsmithing, armoursmithing, jewelry_making (Smelt, Blacksmithing, Weapons, Armour, Jewelry, Improve) | M1 (smelt, blacksmithing) |
| Tailoring | Crafting | Workbench | cloth_tailoring, leatherworking | M2 |
| Alchemy | Crafting | Workbench | alchemy, healing | M2 |
| Cooking | Kitchen | Kitchen / Workbench | cooking (Hot food, Baking, Beverages, Dairy, Mill, Discover) | M2 |
| Butchery | Kitchen | Workbench | butchering (corpse queue) | M2 |
| Farming | Husbandry | Plots | farming (Fields, Garden) | M2 |
| Ranch | Husbandry | Cards (its first tab is Pens) | ranching | M2 |
| Combat | Combat | Combat | fighting (three styles), weaponless | M1 (one area) |
| Arms | Combat | Sheet | 8 weapon, knife and shield skills (practice dummy actions) | M1 (sheet), M2 |
| Archery | Combat | Cards | archery | M2 |
| Thievery | Combat | Cards | lockpicking, stealing | M2 |
| Ghost Hunting | Combat | Cards for now | ghost_hunting (ticket 0228) | M2 |
| Shrine | Faith | Shrine | prayer, channeling | M2 |
| Meditation | Faith | Meditation | meditation | M2 |
| Character | Character | Character | characteristics, skill tree, talents | M1 (basic), M3 |
| Tools | Character | Kit | every kind of tool, the switch that keeps gear up | M1 (sheet), M2 |
| Storytelling | Character | Cards for now | storytelling (ticket 0229) | M2 |
| Bank, Pantry, Shop | fixed | Bank / Bank / Shop | | M1 |
| Collection | fixed | Collection | pets, finds | M3 |
| Homestead | fixed | Homestead | projects and stations | M2 |
| Log, Settings | fixed | Log / Settings | | M1 (minimal), M3 |
| Almanac | fixed | Almanac | generated from content: where from, what uses, drops | M3 |

---

## 14. Test plan

| Kind | Where | What |
|---|---|---|
| Unit | `rules/src/**` | `mul_div`/`apply_mults` edges; every `parse_*` round trip and refusal (`"1.2345678"` at 6, `"1e3"`, a RON float, `"0s"`); `Curve::at` on every segment and both ends; each formula of §9 as a worked-example golden on `fixtures::tiny()`; stack average; tool pick; renames; priests refused Improve |
| Frozen draws | `rules/tests/luck.rs` | first 200 outputs of `ppb_hit`, `span`, `pick_weighted`, the wait for a lucky moment on 3 seeds as constants |
| Properties (proptest, `PROPTEST_RNG_SEED=150` in CI) | `rules/tests/props/*.rs` | **split invariance** (any partition of N ≤ 2,000,000 steps into `Advance`s = one `Advance(N)`, same hash); **away = live** (`Away(N/60)` + random `CatchUp` slices = `Advance(N)`, `away` aside, N/60 ≤ cap); **sink invariance** (`VecSink` vs `AwayReport` same hash); **save round trip** (`from_text(to_text(w))` hash = `w` hash; `to_text` a fixed point); **conservation** (start + produced + bought = end + consumed + sold + eaten, per item); **monotonic** (more skill or tool QL never lowers chance, QL target or speed); **bounds** (skills ≤ 100, QL in [1, 100], stamina in [0, 100], debug overflow checks on); **refusal is pure** (`Err` leaves the hash unchanged); **report adds up** (`AwayReport` totals = `Stats` deltas) |
| Content | `rules/tests/content.rs`, `game/tests/it/*.rs` | one minimal bad file per error kind, each reported with file and line; the present packs (public, or private when checked out) build with no errors |
| Golden saves | `rules/tests/saves/v<N>_*.ron` | each loads and migrates in every later version to a known hash |
| Soak | `rules/tests/soak.rs` | 200 random `legal_commands`, save and reload after each, hash equal (engine 2527 replaces it) |
| View snapshots | `game/tests/views/*.ron` | `ShellView` per page for fixture worlds as RON goldens (`UPDATE_VIEWS=1`); tests never read cells |
| Harness input | `game/tests/it/*.rs`, `demo.rs`, `upgrade.rs` | click a sidebar row opens the page; click a card sends `Start`; right-click opens the item menu; a click outside a modal closes it; the Menu button opens `pause`; no test walks by keys (ADR-0011) |
| Look | `frame-png` goldens | one per page, glyph skin, public files only; the only tests that read cells |
| `play.ron` | repo root | title opens; New game opens `shell`; clicking the first card starts it (`/scene/data/header/active`; a click step needs engine 3472, a tools-only debug channel until then); `wait(20)` then the bank holds a log; `cheat_away_1h` then the away card shows a report; the Menu button opens `pause`; each M1 page opens. Waits ≤ 30 s; long behaviour is in rules tests |
| Title once | `rules/tests/content.rs` | the content refuses the title; the check over the whole repository is not written |
| Leaks | not written (ticket 0522) | with `private/` present, no tracked file equals or quotes a 60-char run of a private `content/**` or `text/**` file (engine `check-leaks` reads neither) |
| Bots and pacing | `rules/src/bots.rs`, `examples/balance.rs` | personas `Focused(skill)`, `Chain(item)`, `Improver(skill)`, `Fighter(area)`, `Casual` (2 h live, 22 h away) deciding every 10 simulated minutes; measures `t_skill_<id>_<20/50/70/90>`, `t_first_<item>`, `coins_per_h`, `stops_per_day`; p10/p50/p90 against `balance/targets.ron` (public stand-in; private bands); PR smoke (2 tries, 50 h), weekly full run |
| Bench | `game/examples/speed.rs`, by wall time and by hand; `cargo shuyi bench` with ticket 0604 | `away_24h_gather` ≤ 250 ms, `away_24h_combat` ≤ 600 ms, `live_frame_idle` ≤ 5 µs, `save_maxed` ≤ 20 ms (native release); wasm measured, slice size adjusted |

Gates per AGENTS.md: `cargo fmt --all --check`, `cargo shuyi lint` (fence + keys), clippy and
tests of touched crates, `cargo shuyi verify`. `verify --complete` stays out of CI until the ship
bar accepts an endless game (engine P16).

---

## 15. Engine gaps and workarounds

Proposal ids refer to `research/engine-ticket-proposals.md`. "New" means neither an open engine
ticket nor a proposal covers it; it needs a proposal before filing (only with Nick's OK).

| Gap | Engine | Workaround here | Remove when |
|---|---|---|---|
| No wall time for a game; missed time while running (`Resume` restarts the clock, `MAX_STEPS` drops late frames) | 2794 (load only); **P1** | `clock.rs` + per-frame owed time (§4.3); `engine-notes.md` | P1 + 2794 land |
| Hours of catch-up sliced with a progress card | P4 (advance command, bounded history) partly; slices game-side | `Session::frame` slices `CatchUp` by a work budget | engine runner |
| Batch luck (binomial) | **P2** | not needed: per-event loop within the bench budget | only if wasm misses the budget |
| A modal over a running simulation | 2367 (parked) | every modal, popup, tooltip inside `Shell` | 2367 |
| Rules crate for a game with no map | 3746 | the grid template's fence copied (0201) | 3746 |
| Decimal text in data | **P6** | `units::dec` | P6 |
| Row ids and row references | **P7**; 2516 (files) | `Names`/`Table` + `Content::build` validation | P7 |
| Save migration; slots/autosave/Continue | 2110; 3276, 3611 | `ron::Value` chain + golden fixtures; `save_auto/prev/head` | 2110, 3276 |
| Web save on hide/close; storage kept | 3043; **P3** | 20 s autosave, export/import, first-run note | 3043, P3 |
| Bounded history for months-long saves | **P4** | `RecentLog` checkpoint + commands | P4 |
| Pacing playtests (quantiles, no per-command record) | 3482; **P5** | `examples/balance.rs` computes p10/p50/p90 itself | P5 |
| Number and duration styles | **P8** | `fmt.rs`, suffixes from text keys, `Arg::Text` | P8 |
| Button / pressable card / icon on a menu item | **P9** | own painters + `buf.hit` | P9 |
| Slot grid for hundreds of items | **P10**; 2354 | own grid of hits, scrolled by `shell/scroll.rs` (no 2D focus: ADR-0011) | P10 |
| Page host (persistent frame, swapping pages) | **P11** | `PageView` enum in `Shell` | P11 |
| A mouse-only game: the engine's Options and Key bindings left by pointer, their questions answered by pointer; the ship bar's `settings` part without Key bindings; `check --target` asking for a pointer | **new** (ticket 0010; [`ROADMAP.md`](ROADMAP.md)) | the game's own Settings page; neither engine screen opened | the new tickets |
| A scroll bar to click | **new** (ticket 0010) | the game's own bar with `SCROLL` hits | the new ticket |
| Clicks in a `play.ron` script | 3472 | Harness `click`/`click_text`; a tools-only debug channel | 3472 |
| Cursor hides after 2 s; no hand over hits | **P13** | hover highlights | P13 |
| Pop-up menu at a hit | **P14** | in-shell `ItemMenu` modal | P14 |
| Held repeat, double click, sideways wheel | **P15** | x1/x10/x100/max buttons, shift-click | P15 |
| Ship bar demands win/lose/restart | **P16** | `verify --complete` out of CI | P16 |
| Short path can't bake a game's own kinds | 3811; **P17** | parse RON at start; bench start-up with full private content | P17 |
| Icon sheets without metadata | 1123, 2274, 3850; **P18** | `skin/icons.ron` describes each grid sheet (cell, origin, gap) and names a cell per icon id (0501) | 3850 |
| Smaller icon sizes | **P19** | 16 px art at 1x, 32 px at 2x only | P19 |
| `check-leaks` ignores data tables/packs | 3784, 4012; **P20** | nothing yet: no check reads them | P20 |
| `.xlsx` player sheets | **P21** | export to CSV by hand into `private/library/`; `examples/import.rs` | P21 |
| Copying picked art from bought packs | **P22** | by hand into the private repo with credits rows | P22 |
| Layout, widget contract, scroll, tabs, tooltips, toasts, floating text | 2329, 3230, 3234, 3266, 4102, 3277 | `shell/layout.rs`, `ListCursor` windows, shell tooltips and toasts | those land |
| UI at window resolution; console that grows | 3231; 2376 (blocked by parked 2323) | 1280×720, `fit`, whole pixels as the player's option (0640) | 3231 / 2376 |
| Short path reads English from one `en.ron` only | **new** ("a language pack in several files on the short path, each replaceable by the private layer, read by check-text and lang-status") | content text in `content/text/en/*.ron` loaded by `Own`, passed as `Arg::Text` | the new ticket |
| `play.ron` has no pointer step (a mouse-only game, ADR-0011) | 3472 | the `click_` debug channels: each click named reaches the shell as the pointer's (tickets 0404, 0408) | 3472 |
| `play.ron` can't pass time without frames | 3469 (until step) partly; **new** if P1 doesn't add a time-passing script step | `cheat_away_1h` debug channel | a script time step |
| `game-green` and dispatch for a second game | **new** (visions-integrations §engine candidates) | skip the engine-status job | that ticket |

---

## 16. Names, the title and sources

- The title is `shuyi.ron` `app.name` (+ `web.title`, kept equal by a test). Text writes `{game}`.
  `app.id` (`com.ibasho.tarrowby`) and `app.storage` (`"tarrowby"`) are final: changing them
  orphans saves [D06].
- Wurm's proper nouns (deities, kingdoms, servers, moon metals, uniques, spells, meditation paths,
  "Moment of inspiration", "Sleep bonus", "Affinity") never appear; `crates/game/tests/deny.ron` lists them and a test builds the
  content, public and private, refusing them (ticket 0223: the list itself never ships, and no
  shipped file names the source game, not even in a comment). Ours: Rested, Talent, Familiarity,
  Homestead, Might/Endurance/Finesse, Reason/Quickness, Resolve/Attunement, Brawn/Craft/Spirit.
  Melvor's names and trade dress (Mastery Pool, Township, Astrology, Slayer, "Welcome Back!", its
  card and pill look) are not used.
- Wurmpedia-derived tables and anything imported from player sheets go to the private repository
  only (`examples/import.rs`, renamed, checked against `tests/deny.ron`); structure may follow a sheet,
  every name, number and combination is our own. The public repo's tuning, tree, shops, materials and
  creatures are our own numbers, and the ones the game plays with.

## 17. Defaults for open design questions (design tickets 0002-0009)

| Id | Ticket | Question | Default used until answered |
|---|---|---|---|
| D01 | 0002 | Offline cap; Rested cap and accrual | 12 h; 8 h at +50% (decided 2026-12-22, 0224); 1 min Rested per 6 min beyond the cap, bed required |
| D02 | 0003 | Console and scale | 1280×720 at 8×16, `fit` (960×540 at 6×12 waits for the answer) |
| D03 | 0004 | Ordination: priests can't improve | strict Wurm rule |
| D04 | 0005 | Death's cost | gear wear only, coins and items kept |
| D05 | 0006 | One character or a household | one character per engine profile |
| D06 | 0007 | Final `app.id`/`storage` and title | decided: `com.ibasho.tarrowby`, `tarrowby`, "Tarrowby Idle" |
| D07 | 0008 | Art family | decided: Raven Fantasy, in the game since 0502 |
| D08 | 0009 | Novice curve (`2x - x²/100` below 20) | off |

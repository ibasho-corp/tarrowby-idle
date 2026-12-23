# Build plan

Tickets for the game, in order, against [`../architecture.md`](../architecture.md)
(section numbers `§` refer to it). The plan's ids are `T01..T52` and `D01..D08`. The design
questions (`D01`-`D08`) and milestone M1 (`T01`-`T17`) are filed as tickets in
`tickets/open/` and are written here by their ticket numbers (the plan id in brackets in
each table's first column). M2 and M3 (`T18`-`T52`) are not filed yet: they keep their plan
ids, and are filed in the block given when their milestone starts (`tickets/README.md`
blocks: `00xx` design, `01xx` process, `02xx` rules and simulation, `03xx` content data,
`04xx` screens and UI, `05xx` art and audio, `06xx` balance and bots, `07xx` tools, `08xx`
release).

Ticket 0222 (2026-12-22) cut and merged the skills: 85 instead of 129 (84 since 0231), on 31 pages. The content packs
below are written for the new list; what a done ticket says it built is left as it was.

Rules for every ticket: one ticket = one branch = one PR unless a PR below groups two; PR ≤ ~3,500
changed lines (hard ceiling ~5,000, generated and RON data counted apart); a ticket edits only the
files it lists, plus one-line appends to the shared files of §3 of `architecture.md`
(`content/fixtures.rs`, `content/validate.rs`, `files/en.ron`, `play.ron`, `shell/intent.rs`);
tests are the review; the gates of AGENTS.md pass. Line counts are changed lines including tests.

Milestones: **M1** the playable vertical slice → **M2** breadth (every skill has data and a
working page) → **M3** depth (the deeper Wurm systems, art, balance, polish).

---

## 0. Before 0201

| Id | What | Notes |
|---|---|---|
| 0100 (B0) | Process and CI bootstrap (the port list of the agent's integrations research: security workflows, ci-result, tickets/ADRs/design skeletons, skills, AGENTS.md merge, THIRD_PARTY_ASSETS, PR template) | Separate plan. 0201, 0202 and 0401 may be written in parallel; they merge after B0 so CI gates them. |

## 1. Design tickets for Nick (`00xx`, `ask-nick`; work proceeds on the defaults)

| Id | Question | Default (architecture §17) | Blocks |
|---|---|---|---|
| 0002 (D01) | Offline cap; Rested cap and accrual | 12 h; 8 h at +50% (decided, 0224); 1 min per 6 min beyond cap, bed required | nothing (tuning data) |
| 0003 (D02) | Console and scale | 960×540 at 6×12, integer | 0401 picks the fallback if the proof fails |
| 0004 (D03) | Ordination blocks improving (strict Wurm rule)? | yes | T23 |
| 0005 (D04) | Cost of death in combat | gear wear only | 0208 |
| 0006 (D05) | One character, or a household later | one per engine profile | freeze of save v1 |
| 0007 (D06) | Final `app.id`/`app.storage`; title shortlist | placeholders; title stays a variable | first handed-out build |
| 0008 (D07) | Art family (Raven Fantasy collection vs cute ELV/Kenmi set) | Raven (decided, in the game since 0502) | 0502 (T48) |
| 0009 (D08) | Novice curve below 20 | off | nothing (tuning) |

---

## 2. M1: the playable vertical slice

Goal: title → shell with sidebar → Woodcutting, Mining, Carpentry and Smithing (smelt +
blacksmithing) pages working with QL, tools with QL and wear → bank and shop → save, load and
offline progress with the away card → one combat area (4 creatures) → Character, Arms and Tools
sheets. The glyph skin, and the picture skin with the first bought art (0501, 0502: T48 moved
from M3, because Nick wants real itch art in the first playable build); public stand-in content.

| Id | Block | Title | Scope | Files touched | Est. lines | Depends on | Parallel with |
|---|---|---|---|---|---|---|---|
| 0201 (T01) | 02xx | Rules crate skeleton and fence | `crates/rules` package (`wurmvor-idle-rules`, lib `rules`), workspace deps (`shuyi-core`, `serde`, `ron`, `schemars`, `proptest`), the grid template's `clippy.toml`, `tests/layers.rs`, adapted `AGENTS.md`; `shuyi.ron` `rules:`, `check_keys`, `check_text`; **every file of §2.1 as a compiling stub**: `Command` with all variants and per-system uninhabited sub-enums, `Event` with all sub-event enums, `World` with every part as a `Default` struct, `Pack` with every kind, `Tuning` with every part, `Hooks::IDLE` and `ORDER`, `Refusal`, `Sim` with `apply` dispatching to stub systems returning `NotYet`; `crates/game` depends on `rules`; `engine-notes.md` (no rules template for map-less games, 3746) | `Cargo.toml`, `crates/rules/**`, `crates/game/Cargo.toml`, `shuyi.ron`, `engine-notes.md` | 1,300 | B0 to merge | 0401 |
| 0202 (T02) | 02xx | Units, decimal text, curves, luck | §5 and §8 in full: newtypes, `mul_div`, `apply_mults`, `Scaled`, `Dec<T>`/`SDec<T>` serde refusing RON floats, `parse_scaled/duration/chance/coins/weight`, `Curve<X, Y>`, `Rngs`, `Draws<N>`, `ppb_hit`, `span`, `pick_weighted`; unit tests; frozen-draw goldens | `crates/rules/src/{units/**,luck.rs}`, `crates/rules/tests/luck.rs` | 1,100 | 0201 | 0401 |
| 0401 (T03) | 04xx | Game UI foundation | Console 960×540 at 6×12 (`CONSOLE`, `shuyi.ron` targets), Terminus 12 BDF in `files-src/` and the re-baked atlas, a `frame-png` proof of the title and a sample panel (fallback to `text(160, 45)` 1280×720 `fit` recorded in 0003 (D02) if it fails); `shell/layout.rs`; `fmt.rs` over raw scaled integers with text-key suffixes; ~~long-form~~ `ActionSet` (the six `UiAction`s only) + `keymap.ron`; **Mouse only (0010, ADR-0011):** no shortcut actions, no `MouseRight` binding; palette roles; `Skin` trait and `GlyphSkin` primitives (frames, pixel bars, pips, icons from `files/skin/glyphs.ron`); `main.rs` → `game::run()`; layout and fmt tests | `crates/game/src/{lib.rs,main.rs,stages.rs (Action only),actions.rs,fmt.rs,shell/layout.rs,skin/mod.rs,skin/glyph/mod.rs}`, `crates/game/files/{keymap,palette,en}.ron`, `files/font/**`, `files/skin/glyphs.ron`, `files-src/ter-u12*.bdf`, `shuyi.ron` (targets, font_atlas) | 1,500 | — | 0201, 0202, 0203 |
| 0203 (T04) | 02xx | Content schema core, loader and validation | `ids.rs` (`Names`, `Table`, ids), `content/{mod,pack,expand,validate}.rs`; kinds chars, groups, pages, skills, materials, items (incl. tool/equip/food stubs), actions (Gather/Make), improve (shape), loot, creatures, areas, prefixes, shops, tuning core/start, renames, text; template expansion with `{m}`, `{m.var}`, `{M}`; every check of §11.3 1-7; `fixtures::tiny()`; game side `content_files.rs`, `text.rs`, `stages::own` (`Own = Arc<Content>`); one bad-file test per error kind | `crates/rules/src/{ids.rs,content/**}`, `crates/rules/tests/content.rs`, `crates/game/src/{content_files.rs,text.rs,stages.rs}` | 1,900 | 0202 | 0401 |
| 0301 (T05) | 03xx | Roster tree and slice stand-ins (data only) | `tree/{chars,groups,pages,skills}.ron` with **all 139 roster ids, 30 pages, 8 groups** (from `roster.json`); `materials.ron`; items, actions and text for the slice: woodcutting (3 trees), mining (rock, iron, copper, tin), carpentry (planks, shafts, handles, a crate), smithing (smelt 3 metals, nails, 4 tool heads, assemble 4 tools), the forge, anvil and campfire given by `tuning/start.ron`; `creatures/woodland.ron`, `loot/woodland.ron` (rat, boar, black wolf, brown bear); one shop; `tuning/core.ron`; `deny.ron`; glyphs for every icon id | `crates/game/files/content/**`, `crates/game/files/skin/glyphs.ron` (append) | 1,600 (RON) | 0203 | 0204 |
| 0204 (T06) | 02xx | World, Sim, the time loop and the bank | `state/{mod,bank,activity}.rs`, `sim.rs` (`Sim::new` from `tuning.start`, `TurnRules`, dispatch, `hash`), `time.rs` (`advance_by`, invariants §4.4), `event.rs` (`VecSink`), `settings.rs`, `cheat.rs`; `Start`/`Stop` with a minimal `work::complete` (consume, give outputs at the source cap; replaced by 0205); `Stack` average; properties: split invariance, refusal is pure, bounds; soak harness skeleton | `crates/rules/src/{state/**,sim.rs,time.rs,event.rs,settings.rs,cheat.rs,work/mod.rs}`, `crates/rules/tests/props/{split,refusal,bounds}.rs` | 1,400 | 0203 | 0301 |
| 0205 (T07) | 02xx | The action engine and `Plan` | §9 in full: effective skill, chance, gain (parent, characteristics, tool skill, cap), QL out (gather, make), tool pick, wear, break, time, familiarity, stamina cost and rest at 0, the 12-step completion order, `Sim::plan` and `Plan`; `gear.rs` tool part; formula goldens on `fixtures::tiny()`; properties: monotonic, conservation | `crates/rules/src/work/**`, `crates/rules/src/gear.rs`, `crates/rules/tests/props/{monotonic,conservation}.rs`, `crates/rules/tests/formulas.rs` | 1,700 | 0204 | 0206, 0207, 0301 |
| 0206 (T08) | 02xx | Away time and catch-up (rules) | `Away`, `CatchUp`, `AwayRun`, `AwayReport` as a `Sink`, the cap via tuning, Rested credit hook (no-op until T41), refusals while a run is open; properties: away = live, sink invariance, report adds up | `crates/rules/src/away.rs`, `crates/rules/tests/props/{away,sink}.rs` | 800 | 0204 | 0205, 0207 |
| 0207 (T09) | 02xx | Saves (rules) | `save/{mod,dto,migrate}.rs`: `SaveFile`, `to_text`, `from_text`, `WorldDto` with string ids, per-part `to_dto/from_dto` for every M1 part, renames, orphans, `edited` hash check, `SaveError`, the `ron::Value` chain (empty), dev golden fixtures (`v1_fresh`, `v1_mid_gather`, `v1_mid_away`) marked unfrozen until 0006 (D05) / first playtest; round-trip property; save size test; soak (200 random commands, reload each) | `crates/rules/src/save/**`, `crates/rules/tests/{saves/**,props/save.rs,soak.rs}` | 1,300 | 0204 | 0205, 0206 |
| 0501 (T48a) | 05xx | The picture skin: sprites by icon id, nine-slice frames, glyph fallback per icon | `skin/picture.rs`: `PictureSkin` wraps `GlyphSkin`; `files/skin/icons.ron` (public placeholder naming nothing; the private copy names sheets, cells or files per icon id, and a nine-slice per frame kind); grid sheets cut by the file's description until engine#3850; whole-zoom sprites (nearest-neighbour), `Skin::icon_in`; glyph per icon without a picture; `skin::chosen` picks the skin at start; validation by file and line; tests on a generated test sheet | `crates/game/src/skin/{mod.rs,picture.rs,glyph/mod.rs}`, `crates/game/files/skin/icons.ron`, `crates/game/tests/it/picture.rs`, `engine-notes.md` | 1,100 | 0401 | 0202-0208, 0301 |
| 0502 (T48b) | 05xx | The first art drop | with Nick's OK to download: the agreed itch packs into `private/library/`, the slice's icons, the four frames and the four creatures into `private/files/skin/` with the private `icons.ron`; `THIRD_PARTY_ASSETS.md` rows and credits; the pin move | private `library/**`, `files/skin/**`; `THIRD_PARTY_ASSETS.md`, `crates/game/files/credits.ron`, `private.rev` | 300 (+ art) | 0501, 0008 (D07), Nick's OK | everything |
| 0402 (T10) | 04xx | Session, wall clock, storage and the title | `clock.rs`; `session/{mod,saves,ring,system}.rs`: `frame()` (owed time, catch-up slices by budget, held ticks), `apply()`, autosave every 20 s and on events, `save_auto/prev/head`, `on_system` via `game.screen_mut::<Shell>()`, `RecentLog` + `crash_record`, hot-reload re-map, export/import text; title Continue/New; tests with `FixedClock` (a 1 h gap gives one `Away`, a clock set back credits 0, slices sum to the gap) | `crates/game/src/{clock.rs,session/**,title.rs,lib.rs (hook wiring)}`, `crates/game/Cargo.toml` (macroquad), `engine-notes.md` (clock) | 1,500 | 0401, 0206, 0207 | 0208 |
| 0403 (T11) | 04xx | The shell frame | `Shell` screen (update/draw/actions/state_hash), `UiState`, `Intent`, `Focus`, `view/{mod,header,sidebar}.rs` (groups and pages from content, fractional bars, active strip, characteristics footer), their glyph painters, `stages::start` and `with_scene`, cheat channels, ~~top-level `Cancel`~~ the header's Menu button → autosave + engine `PauseMenu`; Harness tests (click a sidebar row; ~~keys reach every row~~); **Mouse only (0010, ADR-0011):** no `Focus`, no help row naming keys, no key-path tests; `play.ron`: title → New → `shell` | `crates/game/src/{shell/{mod,state,intent,focus}.rs,view/**,skin/glyph/{shell,header,sidebar}.rs,stages.rs}`, `play.ron` | 1,400 | 0205, 0402 | 0208 |
| 0404 (T12) | 04xx | Skill pages: Cards and Workbench | `pages/{cards,workbench}.rs` (views from `Sim::plan`: chance, pips, time, QL range, takes, tool, familiarity, progress; Workbench detail leads with the QL story) and their painters; start/stop by click ~~and keys~~; view goldens; Harness card click; **Mouse only (0010, ADR-0011):** no focus or key path on cards and recipes; `play.ron`: start the first card, a log arrives | `crates/game/src/{pages/{cards,workbench}.rs,skin/glyph/{cards,workbench}.rs}`, `crates/game/tests/views/**` | 1,600 | 0403 | 0405, 0406, 0407 |
| 0405 (T13) | 04xx | Toasts, floaters, modals and the away card | `shell/{toasts,modal}.rs`: merge-by-key toasts, floating gains, Confirm, Quantity, CatchingUp bar, Away report card, StorageFull; log strip; **Mouse only (0010, ADR-0011):** every modal closes by a click outside or its close mark, never by a key; `play.ron`: `cheat_away_1h` shows the report | `crates/game/src/{shell/toasts.rs,shell/modal.rs,skin/glyph/{toasts,modal}.rs}`, `play.ron` | 1,100 | 0403 | 0404, 0406, 0407 |
| 0406 (T14) | 04xx | Bank and shop | rules `bank_cmd.rs` (`Sell`, `SellBelow`, `Lock`, `Split`), `shop.rs` (`Buy`, bank-slot upgrades with price growth), coins and `price_by_ql`; `pages/{bank,shop}.rs` (grid of 6×3-cell slots on `ListCursor` rows, QL band bars, rarity frame, damage bar, search via `NameBox`, tag tabs, detail pane, ItemMenu on right-click, shift-click bulk) and painters; **Mouse only (0010, ADR-0011):** no key path, no 2D cursor, a scroll bar; rules tests (sell math, conservation with sales); Harness tests | `crates/rules/src/{bank_cmd.rs,shop.rs}`, `crates/game/src/{pages/{bank,shop}.rs,skin/glyph/{bank,shop}.rs}` | 2,000 | 0403, 0205 | 0404, 0405, 0407 |
| 0208 (T15) | 02xx | Combat v1 (rules) | `combat/{mod,swing,spawn,loot}.rs`: `Engage`, `Flee`, Normal mode, swings as checks (§10.5), foe swings, wounds and natural healing (`body.rs` wounds/heal part + its `HOOKS`), auto-flee, kills, loot rolls, fixed raw drops, respawn, death (`Dead` timer, gear damage per 0005, D04), prefixes; creature/area/prefix kinds resolve fully; tests and a 24 h combat bench seed | `crates/rules/src/{combat/**,body.rs}`, `crates/rules/src/content/kinds/{creature,area,prefix,loot}.rs` | 1,500 | 0205 | 0402, 0403, 0404, 0405, 0406 |
| 0407 (T16) | 04xx | Combat page, Arms/Tools sheets, Character, Settings (minimal) | `pages/combat.rs` (area picker, our own fight panel: wounds, foe, swing bars, loot line), `pages/sheet.rs` (passive skill sheets for Arms and Tools), `pages/character.rs` (characteristics, skill tree), `pages/settings.rs` (export/import save, toast kinds, the web storage note), painters; Harness tests; **Mouse only (0010, ADR-0011):** no key path; Settings offers no keys row | `crates/game/src/{pages/{combat,sheet,character,settings}.rs,skin/glyph/{combat,sheet,character,settings}.rs}` | 1,700 | 0208, 0403 | 0404, 0405, 0406 |
| 0601 (T17) | 06xx | Slice closure: scenarios, bots I, bench | `play.ron` scenarios for each slice page and the pause menu; **Mouse only (0010, ADR-0011):** no key-driven scenario in the shell (clicks need engine 3472, debug channels until then); `bots.rs` personas `Focused`, `Chain`, `Casual` with `t_*` measures; `examples/balance.rs` (p10/p50/p90 vs `balance/targets.ron`); a PR smoke CI job (2 tries, 50 h); bench scenarios (`away_24h_gather`, `away_24h_combat`, `live_frame_idle`, `save_maxed`); `docs/design/slice.md` checklist | `play.ron`, `crates/rules/src/bots.rs`, `crates/game/examples/balance.rs`, `balance/targets.ron`, `bench/**`, `.github/workflows/ci.yml` (one job) | 1,200 | 0404-0407, 0208 | — |

**Critical path:** 0201 → 0202 → 0203 → 0204 → {0206, 0207} → 0402 → 0403 → 0404 → 0601 (0205 must also
precede 0403; 0208 → 0407 runs beside the UI lane).

**Agent waves (M1):** 1: 0201, 0401 · 2: 0202, 0501 (0401 continues) · 3: 0203 · 4: 0301, 0204 · 5: 0205,
0206, 0207 · 6: 0402, 0208 · 7: 0403 · 8: 0404, 0405, 0406, 0407 · 9: 0601. 0502 runs whenever 0501 is
merged, 0008 is answered and Nick has said OK to the downloads.

**M1 PRs:** one per ticket (19 PRs), merged in wave order. 0301's stand-ins are public; the private
repository's first files in M1 are 0502's art (a private PR, then the public PR with the pin move).

---

## 3. M2: breadth (every skill's data and page)

First the system v1 tickets that every remaining skill kind needs, then content tickets per
sidebar page (data only, fully parallel), then a closure ticket. Content tickets are **two PRs**:
the private repository's PR (real tables, written from Wurmpedia and player sheets, renamed) and
the public PR (stand-in parity rows for every new id + the `private.rev` pin move), per the
`content-change` / `shuyi-private-files` flow.

### 3.1 Systems v1

| Id | Block | Title | Scope | Files touched | Est. lines | Depends on | Parallel with |
|---|---|---|---|---|---|---|---|
| T18 | 02xx | Modifiers and characteristic effects | `mods.rs` (§10.2): sources (chars, gear, rarity, stations, tracks, familiarity, upgrades, prefixes), `value`, `mult`, `blocks`, `why`; wired into `Plan`; `CharDef.per_point` live; tests per source | `crates/rules/src/mods.rs`, `crates/rules/src/work/plan.rs` (call sites) | 900 | 0205 | T19, T21, T22, T25, T26 |
| T19 | 0220, 0221, 0231 | Upgrading | Rules (0220, done): `improve.rs` (§9.6), passes of our own steps, the limit by skill, a worn thing back to its best first (0231), gear kept up as the character works, `forecast`. Screens (0221): the Upgrade tab, the switch on Tools and Arms, the ways to the tab, the away report's section | `crates/rules/src/{improve.rs,content/kinds/improve.rs}`, `crates/game/src/{pages/upgrade.rs,skin/glyph/upgrade.rs}` | 1,900 each | 0205, 0404 | T18, T21, T22 |
| T20 | 02xx | Projects and stations, Homestead page | `projects.rs`: assemblies whose parts are actions, stations with QL as a `Mods` source, `Req::Station`, fuel as an `Every`; `pages/homestead.rs`; slice's given stations become built ones (tuning.start keeps them for new games) | `crates/rules/src/{projects.rs,content/kinds/project.rs}`, `crates/game/src/{pages/homestead.rs,skin/glyph/homestead.rs}` | 1,700 | T18, 0403 | T19, T21-T23 |
| T21 | 02xx | Farm plots, Plots page | `farm.rs`: plots, sow/tend/harvest as actions, growth `Countdown`s in the passive channel, rot, yields and QL from tending; `pages/plots.rs` | `crates/rules/src/{farm.rs,content/kinds/crop.rs}`, `crates/game/src/{pages/plots.rs,skin/glyph/plots.rs}` | 1,500 | 0205, 0403 | T18-T20, T22 |
| T22 | 02xx | Ranch v1, Pens page | `ranch.rs`: pens (count from upgrades), animal instances, care and product actions (groom, feed, milk, shear, eggs) with condition; no breeding yet; `pages/pens.rs` | `crates/rules/src/{ranch.rs,content/kinds/animal.rs}`, `crates/game/src/{pages/pens.rs,skin/glyph/pens.rs}` | 1,700 | 0205, 0403 | T18-T21 |
| T23 | 02xx | Tracks: faith and meditation | `tracks.rs`: deity choice, prayer's daily table (`Daily`), faith, ordination at 30 (blocks Improve per D03), renounce penalty; meditation path choice and levels on simulated-time cooldowns; `pages/{shrine,meditation}.rs` | `crates/rules/src/{tracks.rs,content/kinds/track.rs}`, `crates/game/src/{pages/{shrine,meditation}.rs,skin/glyph/{shrine,meditation}.rs}` | 1,900 | T18, T19 | T20-T22, T24 |
| T24 | 02xx | Gear and combat v2 | `gear.rs` equipment slots and stats; combat modes Aggressive/Defensive (unlock near weapon skill 50), weapon groups training, shields (block, bash), armour by zone and kind, auto-heal with first-aid covers, corpses as instances, `Butcher` action and auto-butcher, ranged weapon swing variant; combat page v2 (equipment, mode, auto-heal threshold) | `crates/rules/src/{gear.rs,combat/**,body.rs (heal part)}`, `crates/game/src/{pages/combat.rs,skin/glyph/combat.rs}` | 1,900 | 0208, 0407, T18 | T23, T25 |
| T25 | 02xx | Body and food v1 | **Done as 0305, 0307 and 0212 (no hunger, no stamina: Nick).** `body.rs` food part: nutrition, `Eat`, synchronous auto-eat; `FoodDef` live; the Kitchen layout as Workbench + Larder tab | `crates/rules/src/{body.rs (food part),content/kinds/item.rs (food)}`, `crates/game/src/{pages/larder.rs,skin/glyph/larder.rs}` | 1,300 | 0205, 0405 | T18-T22, T24 |
| T26 | 07xx | Import tool and the deny list | `examples/import.rs`: CSV/TSV (sheets exported by hand into `private/library/`) → RON `Pack` drafts in `private/files/content/` with a column-map file and `rename.ron`; dry run and diff; refuses `deny.ron` terms; never writes into `crates/game/files` | `crates/game/examples/import.rs`, `crates/game/files/content/deny.ron` (public part) | 900 | 0203 | all of 3.1 |

### 3.2 Content packs (data only; each = private PR + public parity/pin PR)

| Id | Block | Pack (pages: skills) | Scope | Est. lines (RON) | Depends on | Parallel with |
|---|---|---|---|---|---|---|
| T27 | 03xx | Gathering (foraging, digging and fishing: 0304, done): Woodcutting (woodcutting, forestry), Mining (mining, prospecting), Digging, Fishing, Foraging (foraging, herb_picking) | full tree ladders by species and age, vein nodes with caps, prospect actions, waters and fish tables, patches; items and text | 2,000 (2 private PRs if needed) | 0301, T21 (forestry tending) | T28-T38 |
| T28 | 03xx | Wayfaring (climbing, tracking, mapmaking), Archaeology (archaeology, restoration) | passive effects as `Mods` sources, survey and map items, fragments and restoration | 1,400 | T19, T18 | T27, T29-T38 |
| T29 | 03xx | Refining: Firemaking (firemaking, coal-making), Masonry (masonry, stone cutting), Pottery, Ropemaking | fuel, charcoal piles, stone stations as projects, kiln firing, rope and string | 2,000 | T20 | T27, T28, T30-T38 |
| T30 | 03xx | Carpentry (carpentry full, joinery, boatbuilding), Bowcraft (bowyery, fletching) | wood ladders by material template, furniture, carts and ships as projects, bows and arrows | 2,000 | T19, T20 | T27-T29, T31-T38 |
| T31 | 03xx | Smithing I (smithing, metallurgy, blacksmithing, weaponsmithing) | smelting and alloys (bronze, brass, steel; three original high-tier metals), tool heads, blades, weapon heads, assembly, improve profiles | 2,000 | T19, T20 | T27-T30, T33-T38 |
| T32 | 03xx | Smithing II (armoursmithing, jewelry making, locksmithing) | armour pieces with zones and kinds, shields, rings and settings, locks and keys | 1,800 | T31, T24 | T33-T38 |
| T33 | 03xx | Tailoring (tailoring, cloth, leatherworking), Apothecary (remedies, dyes and salves, healing, first aid) | spinning, loom as a station, cloth and leather gear, tanning, dyes, lye, healing covers for auto-heal | 2,000 | T19, T20, T24 | T27-T32, T34-T38 |
| T34 | 03xx | (Cooking: 0305, 0307, 0308, done) Cooking (cooking, hot food, baking, beverages, dairy, milling), Butchery (butchering) | dishes with nutrition and complexity, containers as tool kinds, mill, corpse products per creature family | 2,000 | T25, T24 | T27-T33, T35-T38 |
| T35 | 03xx | Farming (farming, gardening), Ranch (livestock, milking, taming) | crops and bushes, growth times, species, products, taming actions | 1,800 | T21, T22 | T27-T34, T36-T38 |
| T36 | 03xx | Arms (8 weapon, knife and shield skills) and the bestiary | practice-dummy actions per weapon group (capped by tuning), weapons per group, ~40 generic creatures in 6 areas with prefixes and loot (Wurm-coined monsters renamed) | 2,000 | T24 | T27-T35, T37, T38 |
| T37 | 03xx | Archery, Thievery (lockpicking, stealing, traps) | ranged hunting, found chests and traps (no gain on failed lockpicks) | 1,600 | T24, T20 | T27-T36, T38 |
| T38 | 03xx | Faith pack: Shrine (devotion, prayer, channeling), Meditation | four original deities and domains, prayers, five original meditation paths with title ladders | 1,400 | T23 | T27-T37 |

### 3.3 Closure

| Id | Block | Title | Scope | Files touched | Est. lines | Depends on |
|---|---|---|---|---|---|---|
| T39 | 06xx | Breadth closure | test: every skill in `tree/skills.ron` has an action, is a tool/passive skill used by one, or is listed `deferred` with a reason; `play.ron` sweep opening every page; a view golden per page layout; per-family pacing targets in `balance/targets.ron`; reachability promoted to errors on the private build | `crates/rules/tests/coverage.rs`, `play.ron`, `crates/game/tests/views/**`, `balance/targets.ron` | 900 | T27-T38 |

**Agent waves (M2):** A: T18, T19, T21, T22, T25, T26, T27 · B: T20, T23, T24 · C: T28-T38 as
their systems land (up to 11 content agents at once, disjoint files) · D: T39.

**M2 PRs:** systems one PR each (9); content 2 PRs each (24, split again where a private PR passes
~2,000 lines of RON); closure 1.

---

## 4. M3: depth

| Id | Block | Title | Scope | Files touched | Est. lines | Depends on | Parallel with |
|---|---|---|---|---|---|---|---|
| T40 | 02xx | Rarity sparks | `rarity.rs` (§10.3): active-step clock, windows, nested tiers, tool QL/speed bonus, gain tick, head-to-tool carry; spark banner and rare frames in the UI | `crates/rules/src/rarity.rs`, `crates/game/src/shell/toasts.rs` (kind), `skin/glyph/header.rs` (marker) | 900 | 0205, 0405, T19 | T41-T47 |
| T41 | 02xx | Rested (0306, done), buffs and meal talents | `buffs.rs`: timed buffs, Rested drain while working, `save_rested`, accrual from beyond-cap away time (0206 hook), Sleep action needing a bed; talents via `mix64`, "???" until eaten; Character Talents tab | `crates/rules/src/{buffs.rs,away.rs (hook body)}`, `crates/game/src/pages/character.rs (tab)` | 1,200 | T25, 0206, T20 | T40, T42-T47 |
| T42 | 02xx | Work orders | `queue.rs`: push/remove/clear, auto-advance on out-of-inputs, chains ("mine, smelt, smith"), queue slots from Reason; header queue strip and a queue panel | `crates/rules/src/queue.rs`, `crates/game/src/{pages/queue.rs,skin/glyph/queue.rs}` | 1,000 | 0205, 0403 | T40, T41, T43-T47 |
| T43 | 04xx | Tooltips and breakdowns | `shell/tooltip.rs` with `Mods::why`; ItemMenu polish; **Mouse only (0010, ADR-0011):** ~~a 2D grid cursor for the bank; every-hit-has-a-key-path Harness walk~~ | `crates/game/src/shell/tooltip.rs` | 1,100 | T18, 0406 | T40-T42, T44-T47 |
| T44 | 0215, 0413 (done) | Kitchen discovery and cookbook | `kitchen.rs`: containers × heat × ingredient groups → recipe reveal (structure informed by the player sheet, recipes our own), cookbook page | `crates/rules/src/{kitchen.rs,content/kinds/recipe.rs}`, `crates/game/src/{pages/kitchen.rs,skin/glyph/kitchen.rs}` | 1,600 | T25, T34 | T40-T43, T45-T47 |
| T45 | 02xx | Breeding and traits | `ranch.rs` v2: pairing, pregnancy clock, trait inheritance and new rolls capped by Livestock, trait effects (speed, draft, vigour, hardiness, fertility, negatives) as `Mods` sources | `crates/rules/src/ranch.rs`, `crates/game/src/pages/pens.rs` | 1,500 | T22, T35 | T40-T44, T46 |
| T46 | 02xx | Favor and enchanting | favor pool and slowing regen (`Every` with a period re-read from a curve), channeling enchant actions on instances (power, replace if higher), original enchant families | `crates/rules/src/{tracks.rs (favor),improve.rs (enchant kind)}`, `crates/rules/src/content/kinds/enchant.rs`, `crates/game/src/pages/shrine.rs` | 1,500 | T23, T38 | T40-T45, T47 |
| T47 | 02xx | Combat v3 | focus (a bar over 60 s), stance vs weak zones, special moves at Fighting thresholds, tamed companions fighting alongside, bounty board (our own naming) | `crates/rules/src/combat/**`, `crates/game/src/pages/combat.rs` | 1,800 | T24, T35 | T40-T46 |
| T48 | 05xx | Picture skin and the first art drop | **Moved to M1** as 0501 (the skin) and 0502 (the first art drop): see §2. M3 keeps only the art of later content, brought by each content ticket | — | — | — | — |
| T49 | 04xx | Almanac, Log and Settings | Almanac pages generated from content (where from, what uses, drops, which page); Log page (events, rates per hour, away history); Settings full (number style, toast kinds, autosave interval) | `crates/game/src/pages/{almanac,log,settings}.rs` + painters | 1,500 | T39 | T50-T52 |
| T50 | 06xx | Bots II and balance | personas `Improver`, `Fighter`; autobalance knobs (headroom points, `base_gain`); weekly full run and long-run workflows; issues on band misses | `crates/rules/src/bots.rs`, `crates/game/examples/balance.rs`, `.github/workflows/{balance,long-run}.yml` | 1,200 | 0601, T39 | T49, T51, T52 |
| T51 | 06xx | Performance on the full content | wasm budgets for catch-up and start-up with the private tables; slice size per platform; decide baking (engine 3811/P17) | `bench/**`, `crates/game/src/session/mod.rs` (slice budget) | 800 | T39 | T49, T50, T52 |
| T52 | 0510, 0517 (done) | Audio cues | UI, completion, level-up, spark, loot cues with minimum gaps; `audio.ron` | `crates/game/files/{audio.ron,sfx/**}`, `crates/game/src/shell/mod.rs` (cue calls) | 400 | 0405 | T49-T51 |

**M3 PRs:** one per ticket (T48 moved to M1 as 0501 and 0502).

---

## 5. Summary

| Milestone | Tickets | Code/data lines (est.) | PRs |
|---|---|---|---|
| M1 slice | 0201-0208, 0301, 0401-0407, 0501, 0502, 0601 (0201-0601) | ~26k | 19 |
| M2 breadth | T18-T39 | ~15k code + ~22k RON | ~34 |
| M3 depth | T40-T47, T49-T52 | ~15k | ~14 |

Engine tickets to propose to Nick (never filed without his OK; `engine-change` flow), in order of
value to this plan: P1 (wall time and missed time; removes `clock.rs`), P12 (optional shortcuts),
P8 (number styles), P16 (ship bar for endless games), P4 (bounded history / advance command),
P11 (page host), P9/P10 (button, slot grid), P6/P7 (decimal text, keyed rows), P3 (web storage),
P5 (pacing quantiles), and the two new ones of architecture §15 (several English files on the short
path; a script step that passes time).

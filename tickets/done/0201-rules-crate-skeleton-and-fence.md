---
id: "0201"
title: Rules crate skeleton and fence
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0100"]
nick_input: none
completed: 2026-12-19
---

# 0201 — Rules crate skeleton and fence

## Context

The game's rules live in a pure crate beside `crates/game`
([ADR-0003](../../docs/adr/0003-pure-rules-crate-and-time-as-a-command.md);
[`docs/architecture.md`](../../docs/architecture.md) §0, §1, §2.1, §3, §7).
This ticket **declares, later tickets fill** (§3): it creates every file
of §2.1 as a compiling stub, so every later ticket edits only its own
files and up to ~10 agents can work at once. It is the first ticket of
the critical path ([`docs/plan/build-plan.md`](../../docs/plan/build-plan.md) §2).

The engine has no rules template for a game without a map (engine ticket
3746), so the grid template's fence is copied by hand (§1.3, §15).

## Nick input

None.

## Scope

**In** (build plan T01, as written):
- `crates/rules` package (`wurmvor-idle-rules`, lib `rules`), workspace
  deps (`shuyi-core`, `serde`, `ron`, `schemars`, `proptest`), the grid
  template's `clippy.toml`, `tests/layers.rs`, adapted `AGENTS.md`;
  `shuyi.ron` `rules:`, `check_keys`, `check_text`.
- **Every file of §2.1 as a compiling stub**: `Command` with all variants
  and per-system uninhabited sub-enums, `Event` with all sub-event enums,
  `World` with every part as a `Default` struct, `Pack` with every kind,
  `Tuning` with every part, `Hooks::IDLE` and `ORDER`, `Refusal`, `Sim`
  with `apply` dispatching to stub systems returning `NotYet`.
- `crates/game` depends on `rules`; `engine-notes.md` (no rules template
  for map-less games, 3746).

**Out (do not do):**
- Any behaviour: units (0202), content loading (0203), the time loop and
  bank (0204), the action engine (0205). Stubs return `Refusal::NotYet`,
  `Hooks::IDLE`, empty structs.
- `crates/game` code beyond the dependency line.

Files touched: `Cargo.toml`, `crates/rules/**`, `crates/game/Cargo.toml`,
`shuyi.ron`, `engine-notes.md`.

## Implementation steps

1. Workspace `Cargo.toml` (§1.1): `shuyi-core` at the engine pin, `serde`,
   `ron = "0.12"`, `schemars` (no default features, derive), `proptest`.
   Keep the existing `shuyi*` entries.
2. `crates/rules/Cargo.toml` as §1.2: features `schema`, `cheats`; deps
   `shuyi-core`, `shuyi-assets`, `serde`, `ron`, optional `schemars`;
   dev-dep `proptest`. Never `shuyi`, `shuyi-ui`, `shuyi-app`,
   `macroquad`, `rand`.
3. The fence (§1.3): copy `templates/shuyi-default/stages/top-down-grid/crates/rules/clippy.toml`
   and `tests/layers.rs` verbatim from the engine at the pin (the
   engine's source at the pinned `rev`, not memory); `crates/rules/AGENTS.md`
   from the template with the grid wording replaced by pointers to
   `docs/architecture.md` §7–§14.
4. `shuyi.ron`: `rules: "wurmvor-idle-rules"`; `check_keys.rust` adds
   `crates/rules/src`; `check_text` as the grid stage's
   (`dir: "crates/game/src"`, `max_literals: 0`).
5. Every §2.1 file as a stub, following §3 exactly:
   - `lib.rs`: module list and re-exports (`Sim`, `Command`, `Event`,
     `Refusal`, `Content`, units, ids).
   - `command.rs`: `Command` with every variant of §7.3 (`Advance`,
     `Away`, `CatchUp`, `Start`, `Stop`, `Bank`, `Gear`, `Shop`, `Body`,
     `Queue`, `Fight`, `Project`, `Farm`, `Ranch`, `Track`, `Kitchen`,
     `Setting`, `Cheat` behind `cheats`); `Holding`.
   - Each system file (`bank_cmd`, `gear`, `shop`, `body`, `queue`,
     `combat/{mod,swing,spawn,loot}`, `projects`, `farm`, `ranch`,
     `tracks`, `kitchen`, `settings`, `cheat`, `improve`, `buffs`,
     `rarity`, `away`, `mods`): `pub enum XCmd {}`, `#[derive(Default, Clone,
     Debug, PartialEq, Eq, Serialize, Deserialize)] pub struct X {}`,
     `pub(crate) const HOOKS: Hooks = Hooks::IDLE` where §4.4 lists one,
     `fn apply(sim, cmd, sink) -> Result<(), Refusal>` returning
     `Err(Refusal::NotYet)`, its sub-event enum (`CombatEvent`,
     `ProjectEvent`, `FarmEvent`, `RanchEvent`, `TrackEvent`) empty.
   - `event.rs`: `Event` with every variant of §7.4, `StopReason`,
     `Sink`; `refusal.rs`: `Refusal` of §7.5.
   - `state/{mod,bank,activity}.rs`: `World` of §7.1 with every part
     (`Default` structs), `Activity::Idle` only filled.
   - `time.rs`: `Hooks`, `Hooks::IDLE`, `ORDER` with the 8 entries of
     §4.4 in that order; `advance_by` stub.
   - `sim.rs`: `Sim { content, world }`, `TurnRules for Sim` with `apply`
     dispatching each `Command` to its system's `apply` (stubs give
     `NotYet`); `Never`.
   - `content/{mod,pack,expand,validate,fixtures}.rs` and
     `content/kinds/*.rs` (every kind of §2.1): `Pack` with every
     `Option<Vec<Raw…>>` of §11.1, empty `Raw…`/`…Def` structs, `Tuning`
     with every part of §6 as `Default` structs.
   - `units/{mod,dec,curve}.rs`, `luck.rs`, `ids.rs`, `work/{mod,plan}.rs`,
     `save/{mod,dto,migrate}.rs`, `bots.rs`: empty modules or the type
     names later tickets fill, as needed to compile.
6. `crates/game/Cargo.toml`: `rules = { package = "wurmvor-idle-rules", path = "../rules" }`.
7. `engine-notes.md` (create if missing): "no rules template for a
   map-less game; fence copied by hand (engine 3746), engine rev
   `aec2415747a268641d67bf8253ec800192bcdad7`".

Estimated size: about 1,300 changed lines (mostly stubs).

## Acceptance criteria

- [ ] `cargo build --workspace` and `cargo test -p wurmvor-idle-rules` pass; `tests/layers.rs` passes.
- [ ] `cargo shuyi lint` passes with the fence (no `HashMap`, floats, clocks, `rand` in the rules).
- [ ] Every file in §2.1 exists; `Command`, `Event`, `World`, `Pack`, `Tuning`, `ORDER` list every part named in the architecture.
- [ ] Every non-time command returns `Err(Refusal::NotYet)`; `Sim::check` never panics.
- [ ] No Rust or RON in `crates/rules` names the title.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (this one changes none).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: a stub `Command` round-trips through RON; `apply` of each stub returns `NotYet` and leaves `World` unchanged.
- Integration: `tests/layers.rs` (copied).

## Completion notes

**What was done**

- `crates/rules` (package `wurmvor-idle-rules`, lib `rules`): every file
  of `docs/architecture.md` §2.1 exists and compiles. Each system file
  has its empty command enum (`#[expect(clippy::empty_enums)]`, so the
  lint fails once a ticket adds a variant and forgets the attribute), its
  `Default` state struct, its idle `HOOKS` where §4.4 lists one, its
  tuning part and sub-event enum where it has one, and an `apply` the
  `Sim` dispatches to. `Command`, `Event`, `World`, `Pack`, `Tuning` and
  `ORDER` list every part named in the architecture.
- The fence: `clippy.toml` and `tests/layers.rs` copied verbatim from the
  grid template at the pin, `AGENTS.md` adapted (pointers to the
  architecture's sections), `CLAUDE.md` copied. `shuyi.ron` names the
  crate (`rules:`), so `cargo shuyi lint` runs the fence; `check_keys`
  reads `crates/rules/src`; `check_text` was already the grid stage's.
- Workspace deps `shuyi-core`, `serde`, `ron`, `schemars`, `proptest`;
  `crates/game` depends on `rules` and its `tools` feature turns on
  `rules/schema` and `rules/cheats` (§1.4), so the cheat code is checked
  by the workspace's clippy and tests.
- Tests (`tests/stubs.rs`): commands round-trip through RON (examples and
  a property); `Away`, `CatchUp`, `Start` and `Stop` refuse with `NotYet`
  in both `check` and `apply` and leave `World` equal; `Advance` moves
  only `now`; `check` never panics (property); legal commands pass
  `check`; the game never ends.
- `engine-notes.md` created with the 3746 note.

**Deviations**

- To compile, the stub declares the few shapes `Command`, `Event` and
  `Refusal` carry, exactly as the architecture writes them: the dense id
  newtypes (`ids.rs`, 0203 adds `Names`/`Table`), the unit newtypes
  (`units/mod.rs`, 0202 adds their scales and methods), `Rngs::new`
  (`luck.rs`), `StackKey` and `Rarity` (`state/bank.rs`), `Until` and
  `ImproveStep` (`state/activity.rs`), `Req` (`content/kinds/action.rs`)
  and `StopReason`. `Activity` has only `Idle`.
- `time::advance_by` holds §4.4's loop as written: with every hook idle
  it only moves `now`, and a stub that ignored the hooks would leave them
  dead code. 0204 owns it and its tests.
- `Sim::apply` runs a command on a clone and keeps it only on success
  (never half-applies); `check` runs it on a clone. 0204 may replace this.
- `VecSink.cap == 0` keeps every event (so `VecSink::default()` works).
- Kinds §2.1 doesn't place: groups live in `kinds/page.rs`, prefixes in
  `kinds/creature.rs`, species in `kinds/animal.rs`, enchants in
  `kinds/item.rs`, `RawBuff`/`BuffDef` in `buffs.rs`, `RawRename` in
  `content/pack.rs`. Each system's tuning part is in its own file
  (`BodyTuning` in `body.rs`, `FaithTuning` in `tracks.rs`...); core and
  start are in `kinds/tuning.rs` with `Tuning` and `RawTuning`.
- `content/kinds/mod.rs` added (Rust needs it); `Content` holds only
  `tuning` until 0203.
- `cargo-machete` would flag the game's unused `rules` dependency: it is
  in the game's `ignored` list until the UI and content tickets read it.

**Engine gaps**

- No rules crate for a game without a map (engine 3746): the grid
  template's fence copied by hand (`engine-notes.md`).

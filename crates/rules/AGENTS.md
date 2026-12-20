# AGENTS.md: the rules

`crates/rules` is the game's rules: pure and deterministic. No I/O, no
clock, no floats, no randomness but the seeded `SimRng`s kept in the
state. The state changes only through commands (`TurnRules::apply`),
and time is a command too (`Advance`, `Away`, `CatchUp`). The same seed
and the same commands always give the same game, which replays, bots,
away time and tests rest on.

Clippy (`crates/rules/clippy.toml`) and the layers test
(`crates/rules/tests/layers.rs`) turn these rules into errors, each
saying what to use instead (the `shuyi-gates` skill has the table), and
`cargo shuyi lint` reports them with their file and line. Fix a
failure in the code, never by loosening `clippy.toml` or the test (a
test that must use a float writes
`#[expect(clippy::disallowed_types, reason = "...")]`). Both files are
the engine's grid template's, copied by hand (no map-less rules template
yet: engine ticket 3746, `engine-notes.md`).

A type the game's tools show derives
`#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]` beside
`Serialize`, or the game's tools don't build.

How the rules are laid out, and why, is `docs/architecture.md`:

| Section | What |
| ------- | ---- |
| §2.1, §3 | every file here, its owner ticket, and the stub discipline: a ticket edits only its own files; the shared ones are append-only |
| §4 | the time model: steps, the commands that move time, the one `advance_by` loop and its invariants |
| §5, §8 | decimal fixed-point units, numbers written as text, curves; luck as a fixed count of raw draws per event |
| §6, §11 | ids, the built `Content`, the RON content schema and its validation |
| §7 | `World`, `Sim`, `Command`, `Event`, `Refusal` |
| §9, §10 | the action engine and the other systems |
| §12 | the save format and migrations |
| §14 | the test plan: goldens, properties, soak |

Rules of thumb that review checks:

- `usize` never appears in a saved or hashed type; every `Vec` indexed by
  a dense id is sized from `Content` when the world is made.
- No `HashMap`/`HashSet`: `BTreeMap`/`BTreeSet`, so order never changes.
- Every event draws a fixed count of raw numbers, used or not.
- A refused command changes nothing; a test compares the state's hash.
- No Rust or RON here names the game's title: it lives in `shuyi.ron`.

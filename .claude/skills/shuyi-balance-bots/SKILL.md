---
name: shuyi-balance-bots
description: Use when a game needs to know how hard a stage is, whether it can be won, whether a change made it easier, or which setting puts the bots in a designer's band. Covers bots, pilots, `shuyi playtest` and `shuyi autobalance`. Not for writing rules (shuyi-stage-grid), exact outcomes (shuyi-test) or a record that replays wrong (shuyi-debug-replay).
license: MIT OR Apache-2.0
metadata:
  version: "1.0"
---

# Bots that play a stage and report

A bot is a player made of code. It plays the game's rules (`TurnRules`)
to the end, so a stage is measured, not guessed: how often a careful
player wins, how often a random one does, how many turns it takes. All
of it is in whole numbers and from seeds, so the same input gives the
same report on every machine and every thread count.

## When to use it

- A stage should be winnable, or about this hard: say so as data and
  check it on every change.
- A change to the rules or a map moved the difficulty, and you need to
  see how far.
- The designer wants a stage tuned until its bots land in their bands.

## When not to

- Writing the rules themselves: `shuyi-stage-grid`.
- A test that one script gives one exact state: `shuyi-test`.
- A record that plays differently twice: `shuyi-debug-replay`.

## Steps

1. **A plain run.** `cargo shuyi playtest --tries 20` plays 20 tries
   with the game's bot, from seeds 0 to 19: how each ended, its turns,
   the game's measures, the outcomes counted and the spread of the turns
   and measures, and with `--json` a record of each
   (`/result/0/entrants/0/tries/<n>/record`) that `cargo shuyi replay`
   replays. A game made with `shuyi new --template grid` gives one, the
   engine's `RandomBot`: its stage's `GameTools::playtest_plan` is a plan
   with one entrant and no checks, so it judges nothing and passes when
   every try played. Each try is played by `shuyi_core::play` and given
   as a `PlayedTry`: the try, the commands applied and its record.

2. **Name the bots.** A playtest's entrants are bots with names. Each is
   an `Entrant<S, R>` (`shuyi::prelude::test::playtest`): its `name`, the
   stage as it plays it from a seed (`start`), one bot per side
   (`bots`), and a `Measure` of a try (`observe` each command, `finish`
   with the try's named measures, such as `won` 1 or 0 and `turns`).

3. **Give a bot that plans a copy to plan on.** The rules implement
   `Determinize`: a copy of the state as one side knows it, the luck to
   come redrawn from a seed (`SimRng::new(seed)` in place of the
   state's), anything the other sides hide dealt again. Never clone the
   state for a bot: it would see the rolls to come. Then:
   - `Rollout` tries each of its first commands (`Order`, or
     `Unordered`) on copies, plays each on with a `Playout` (any `Bot`),
     and keeps the one whose copies ended best (`Evaluate`, a score in
     whole points). `RolloutSettings::new(horizon)` with
     `.with_candidates(n)`, `.with_samples(n)`, `.with_commands(n)` and
     `.with_temperature(n)` says how hard it thinks, in work units, never
     time.
   - `TurnPlan` (with `PlanSettings::DEFAULT` and its `with_` methods)
     plans a side's whole turn of several commands the same way.
   - Either one's `Order` decides what it tries at all: see *Candidate
     orders* below.

4. **Write the checks as data**, a file of `Check`s the tools read
   (keep it outside `files/`: it is the tools' data, not the game's):

   ```ron
   [
       Rate(entrant: "rollout", success: [(measure: "won", min: Some(1))],
            band: (min: 80, max: 100), floor: Some(50)),
       Median(entrant: "rollout", measure: "turns", among: [(measure: "won", min: Some(1))],
              want: Lower, than: "random"),
       Gap(entrant: "rollout", than: "random", success: [(measure: "won", min: Some(1))],
           most: 60),
       Quantile(entrant: "rollout", measure: "turns", q: 90, band: (min: 40, max: 80)),
   ]
   ```

   A `Rate` is the share of an entrant's tries that meet every
   `success` condition, judged with its 95% interval (a Wilson score
   interval in whole percents, `Band::interval`): inside its `band` (✓);
   under it (✗ too hard) or over it (⚠ too easy) only when the whole
   interval is out; out with the interval still reaching the band,
   `~ maybe too hard` or `~ maybe too easy`. On 100 tries a share carries
   about ±10 points of noise, so 49/100 against a band from 50 is a maybe
   (`band 50–75% · 95% 40–58%`), and 15/100 a sure miss: play more tries
   before retuning on a maybe. Under its `floor` the run is blocked, and
   that alone fails `playtest`; the floor is judged on the share itself,
   never the interval. A `Median` compares a measure between two
   entrants. A `Gap` says `entrant`'s share of tries meeting `success`
   is at most `most` percentage points over `than`'s (the bot with the
   best deck wins at most 15 points more often than the one with the
   starter deck), compared in integers across any two try counts. It is
   ✓ or ✗ in the report, and never blocks a run. A `Quantile` is the
   `q`-th percentile (1 to 99, nearest rank: the value at rank
   `ceil(q × n / 100)` of the sorted values) of a measure over the
   entrant's tries that have it, which must fall in `band` (in the
   measure's own units, ends included): pacing, "the slow tenth reach
   the mark by turn 80". Out of the band, or no try having the measure,
   blocks the run like a floor. Every report also gives each measure's
   p10, p50 and p90 in the answer's `quantiles` (and `playtest`'s history
   names a quantile check that moved: `was p90 of turns 120`). A try of
   millions of turns sets `keep_commands = false` on its plan and plays
   with `play_try_lean`, which keeps the count of commands and no
   record.

5. **Give the plan.** The stage's `GameTools::playtest_plan` returns a
   `PlaytestPlan::new(title, entrants, checks, play)`: the entrants by
   name (and a label each, if any), a function from the names that play
   to the checks that name only them, and one try of one entrant from
   one seed, most simply `play_try(&stage, &entrant, seed, turns)`: the
   try, the commands applied, and the entrant's record of it for
   `replay`, if it gives one (`Entrant::record`, from the seed and the
   commands). `groups` names sets of entrants, and `default_entrants` the
   ones that play when none is asked for. A game with several stages
   lists their ids in `playtest_stages`, and changes the defaults (100
   tries from seed 0, to turn 200) in `playtest_defaults`. Its `summary`
   gives each entrant (in `entrants` order) the numbers a designer reads
   first, over its measures, as `playtest::Summary` items that may live
   in a data file: `Sum(measure: "won")` prints `won 83/100`,
   `Spread(measure: "deaths", up_to: 3)` `deaths per try 0: 30  1: 21
   2: 25  3+: 24`, `Most(prefix: "fell ", skip_suffix: Some(" turn"))`
   `most: scout 41×`, and `Median` and `Max` `items median 1`. Each takes
   a `label`; a missing measure counts as 0.

6. **Run it:**

   ```bash
   cargo shuyi playtest
   cargo shuyi playtest --tries 20 --seed 0 --turns 200
   cargo shuyi playtest --entrant rollout --report playtest.json
   cargo shuyi playtest --every-stage
   ```

   `--stage <id>` picks a stage (needed when the game has several),
   `--entrant` picks entrants or a group, `--threads` the cores to
   play on, and `--time <seconds>` stops with the seeds every entrant
   finished (the report that many `--tries` give; `tries_played` says
   how many). The tries run on every core, and the report never depends
   on how many. The answer's `result` holds one report per stage: each
   entrant's tries with their measures, each check with what it found
   (`found.Rate.verdict` is `Within`, `Below`, `Above`, `MaybeBelow` or
   `MaybeAbove`, and `found.Rate.interval` its 95% interval, `[lo, hi]`;
   `found.Gap.verdict` is `Within` or `Over`), `blocked`,
   each entrant's seconds per try and the stage's `seconds`, the numbers
   that change with the machine, and each entrant's `summary` lines.

   Every run is kept in a history, one JSON line per run in
   `target/playtest-history/<stage>-<entrants>[-<options>].jsonl`
   (`--history <dir>` keeps it elsewhere, `--no-history` keeps none).
   The next run of the same stage, entrants and options says what each
   entrant was then, after its line (`· was 47/100 succeed`, from its
   first rate check, else its first summary item), and ends with
   `previous <date> · commit <hash>`; in JSON, each entrant's `was` and
   the report's `previous`. Change a stage, run again, and read the
   `was`. `--brief` leaves out the line per try.

   In CI, the engine's reusable workflow plays every stage when a lever
   changed (`uses: ibasho-corp/shuyi-engine/.github/workflows/playtest.yml@<commit>`;
   a `grid` game has it in `.github/workflows/playtest.yml`). Its inputs:
   `paths` (patterns that play, `!pattern` that don't), or `levers`, a
   script of the game's that reads the changed paths and prints
   `play=true` or `play=false`; `working-directory`, `system-packages`,
   `build`, `command`, `allow-no-plan` and `timeout-minutes`. It fails
   only on a floor or a broken playtest. A new `grid` game's plan is its
   bot run, so it doesn't pass `allow-no-plan: true`; a game whose tools
   give no plan yet passes it, and drops it once the plan is written.
   Give the caller the `concurrency` that never
   cancels a push (`group: playtest-${{ github.event_name == 'push' &&
   github.sha || github.ref }}`, `cancel-in-progress: ${{
   github.event_name != 'push' }}`), or a push's lever goes unplayed.
   The engine's `docs/contract.md`, *The playtest in CI*, has the rest.

7. **Tune the stage, never the bots.** `cargo shuyi autobalance` changes
   the stage with the game's knobs until every rate is in its band, then
   says the smallest change it found in the knobs' own words, why it
   stopped, and the reports before and after:

   ```bash
   cargo shuyi autobalance --budget 100
   cargo shuyi autobalance --stage <id> --entrant rollout --time 60 --threads 4
   cargo shuyi autobalance --apply
   ```

   `--budget` caps the evaluations (100), `--time` stops after that many
   seconds with the best setting seen (what it finds then depends on the
   machine, and a limit says so), and `--apply` has the game write the
   changed stage to its files. The search plays the same seeds for
   every setting, so settings compare on the same luck. A game gives it
   an `AutobalancePlan` (its `GameTools::autobalance_plan`): the
   entrants and checks as its playtest has them, and a
   `Tunable::new(stage, knobs, play, write)` over the game's own stage
   type `S`. Each knob is a `Knob<S>`: a `name`, a `range` of integer
   steps holding 0 (the stage as authored), a `stride`, `apply` (the
   stage moved that many steps, or `None` where it can't) and
   `describe`. The game writes no command, thread or time limit of its
   own. A new `grid` game has no plan: [references/autobalance.md](references/autobalance.md)
   writes one, with a knob of the wanderer's start.

## A game that steps in time: pilots

A `TickSim` game (snake, an arcade game) has no commands to choose, so
its bots are **pilots**: one a seat, each giving its seat's
`SeatInput` every step (`Pilot<S>::input(&sim)`, in
`shuyi::core::prelude` with the `bots` feature). Seed each from
`bot_seed(seed)` and its seat, `bot_seed(seed).wrapping_add(seat)`, so
two pilots of one kind don't press alike.

- `RandomPilot::new(actions, seed).with_every(n)` taps one of its
  `ActionId`s every `n` steps: the baseline.
- `LookaheadPilot::new(moves, evaluate, seed)` plans on clones of the
  whole state (`Clone`), so it sees what the state holds: the luck to
  come, and anything the game hides from a seat. A game whose seats
  mustn't see it hands the pilot a seat's view to clone, or deals the
  hidden things again before cloning, as `Determinize` does for turn
  games (ADR-0183). Every `.with_every(n)` steps it gives each
  `Move` (a `SeatInput` held for some steps, `Move::new(input, steps)`)
  to a clone, rolls it `.with_horizon(n)` steps on, scores it with
  `evaluate: Fn(&S) -> i64` and plays the best, ties drawn by its seed.
  A decision costs moves × horizon work units (`units()`). Score so a
  clone that scores then dies still looks good when the pilot decides
  again before the death: snake's `promise` makes a meal worth more than
  a death, so it eats food by a wall.

The entrant is a `TickEntrant<St, S>` (`shuyi::prelude::test`):
`name`, `start(stage, seed)`, `pilots(seed)` (by seat: a lookahead
pilot of any seat but 0 is told its seat, `.with_seat(seat)`, or it
plans as seat 0), a `TickMeasure`
(`observe` each step's events, `finish` at the end), `outcome` (the
end's `Debug` text, `None` while it plays on) and `record(seed)` (an
empty `TickRecord`, filled step by step for `replay`). Its tries are
the same `Tried`, judged by the same checks: `run_ticks` plays them on
one thread, and `PlaytestPlan::ticks(title, stage, entrants, checks)`
gives `playtest` a plan. On a short-path game a function of its own
part builds it, `fn plan(own: &Own) -> Result<PlaytestPlan, String>`,
given as `BasicTools::with_playtest(plan, Tries::new(20).with_turns(3600))`.
A try's turns are its steps: `--turns 3600` is a minute.
`examples/snake/src/tools.rs` is the whole of it.

## Targets by tier, and personas as data

- **Targets by tier.** A game with tiers of stages (easy, hard) writes
  what each entrant should achieve once, as
  `shuyi::prelude::test::playtest::Targets`: `success` per entrant, `bands`
  per tier and entrant, `floors`, `medians`, and `gaps`, each
  `(entrant, than, success, most)` as a `Gap` check has them.
  `Targets::checks(&tier, &entrants)` gives a stage's checks, and
  `unknown_entrants` names a file's typos.
- **Kinds of stage.** A stage of a kind the game names (a time trial, a
  hold) takes `kinds: {"trial": (bands: {..}, medians: false)}`:
  `Targets::checks_of(&tier, &["trial"], &entrants)` lays each kind's
  bands for the tier over the tier's, entrant by entrant (a later kind
  wins), and leaves the medians out if a kind says `medians: false`, for
  a stage that lasts the same however it is played. `medians` is true
  when left out. The gaps stay on every kind: a gap of successes doesn't
  hang on how long a stage lasts. Each median and gap is checked only
  where both its entrants play.
- **Personas.** A kind of player is data (`shuyi_core::bots::weigh`): a
  `Persona` holds its `PlanSettings`, its weights by the game's feature
  names, and the game's own extras. `Weighted { weights, counts }` turns
  the game's counts of its features into an `Evaluate` for the bots that
  plan. A weight that names no feature of the game is an
  `UnknownFeature` error.

## Threat areas: bots that read the danger zone

A bot that plays like a person sees what a player sees: which tiles each
foe can strike next turn, and the forecasts. All in `shuyi_core::threat`:

- **Areas.** `strike_area(&stops, &ranges)` is the tiles a piece strikes
  from the tiles it can stop on (most often its `reachable(..).tiles()`
  less the tiles others hold), with `ranges` its inclusive Manhattan
  `(min, max)` pairs; it threatens its stops too. A piece that never
  moves uses `strike_area_from(w, h, at, &ranges)`.
- **Threats.** `Threats::new(vec![Threat::new(id, area), ..])`:
  `safe(tile)` is whether no foe reaches it, `reaches(tile)` names the
  foes that do, `zone()` is the whole danger zone.
- **Danger.** `threats.danger(tile, |id| forecast)` adds up the game's
  `Strike::DEFAULT.with_expected(e).with_all_hit(a).with_struck_back(b)`
  for every foe that reaches the tile (expected values in hundredths:
  hit chance in percent times damage; `None` for a foe that wouldn't
  strike). Every threat
  counts: never guess which foe the other side picks. Caps (at most the
  target's health) are the game's, on the `Danger` it gets back.
- **Goals.** `GoalDistance::new(w, h, goals)` and `distance(kind, from,
  cost)` give the walk from a tile to the nearest goal for each movement
  kind, built once per kind (so `cost` must not change for a kind). A
  goal's tile is free to enter, as a foe to reach stands on it.

Feed these to a persona's feature counts (`Weighted`): tiles left in
danger, expected damage taken, steps to the goal.

## Candidate orders: what a planner tries first

`TurnPlan` and `Rollout` try only the first `candidates` commands of
their `Order`. The legal order cut at ten holds one piece's attack in
every flavour and nothing else, and the bot stalls. Give it a ranked
order instead (ADR-0044):

- **Any game:** `ranked_order(items, last, cap)` from
  `Ranked::new(command, group, value, key)`: groups ascending, the best
  `value` first, one per `key` first (all firsts, then all seconds), and
  `last` (the end of the turn) always within `cap`. A deck-builder's:
  damage plays in group 0 keyed by target, draws in group 1, the end
  last.
- **Grid games:** `TacticsOrder::new(hooks, cap)` with the game's
  `OrderHooks`: `prepare` builds the state's `Threats` and
  `GoalDistance`, `classify` tags each command (`Kind::Strike`,
  `Extra`, `Step`, `Spare`, `End`, `Drop`, `Other`), `pick` is the game's AI's
  own command, and `at`, `distance`, `safe` answer from them. Its eight
  steps: each piece's best strike on each target, the pick, the extras,
  each piece's advance (its step nearest the goals by walking, if
  nearer than where it stands), each piece's hold (its safe step
  nearest the goals, if not its advance), the other ways of striking,
  the rest, and the end.
- **Pieces with several targets:**
  `.with_targets_after_steps(true)` lists each piece's best strike only
  in step 1; its best on each other target comes after the holds, then
  the other ways. Without it, three pieces with three targets each fill
  a cap of ten with blows and no piece's advance is tried (ADR-0145).
- **Nothing left to fear:** tag a command `Kind::Spare { step }` to try
  it only as the pick or, with `Some((piece, dest))`, as that piece's
  advance or hold, never in the rest: once a floor is cleared, only the
  step towards the stairs is worth a place.

Give the order the planner's own `candidates` as its `cap`, or the end
can fall past the planner's cut. What a strike or a heal is and what it
is worth stay the game's, in `classify`.

## When it fails

Branch on the answer's `code`, never its message:

- `SH3001`: the game's tools don't offer it: give the stage's
  `GameTools` a `playtest_plan` or an `autobalance_plan`.
- `SH3002`: the game's tools failed: a checks file that doesn't read, a
  check naming an entrant the game doesn't have, a stage that doesn't
  build. The answer's `error` says which.
- `SH0001`: a wrong option, or a `--stage` or `--entrant` the game
  doesn't have: the answer's error says which.
- `SH3004`: `playtest`'s history can't be written: the error names the
  file. The reports are in the answer still.
- `SH3005`: the game's tool program didn't build.

A `playtest` that ran and is `ok: false` has a rate under its floor
(`blocked`): the stage can't be won as the checks want. `autobalance`
is `ok: false` while a rate is outside its band.

## Worked example

[`example.ron`](example.ron) runs on a new `grid` game: `bots 5` plays
it; `playtest` answers `SH3001`; then the rules get a `Determinize`, the
stage's tools a plan with a random bot and a rollout bot, and a
`playtest.ron` their bands. 20 tries each put both rates in their bands,
with the rollout bot faster, then one entrant plays alone into a report
file. A band moved out of reach, with a floor, blocks the run. `lint`,
`fmt` and clippy pass. It leaves `autobalance` out: the reference
shows it.

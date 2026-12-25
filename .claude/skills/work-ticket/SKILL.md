---
name: work-ticket
description: Use when asked to "work ticket NNNN", "do the next ticket", or to start any implementation work in this repo. Covers picking up, implementing, verifying, archiving and the PR of one ticket from tickets/open/. Not for writing a new ticket (write-ticket) or a design question (ask-nick).
metadata:
  version: "1.0"
---

# Work a ticket

One ticket = one branch = one PR. Do **only** what the ticket says. This
repo's owner (Nick) does not review code; CI and this checklist are the
review, so discipline here is the whole quality system.

## 0. Orient (every session, ~2 minutes)

1. Read `tickets/README.md`.
2. Read the ticket file fully, then every ADR and design doc it links.

## 1. Choose the ticket

- If the user named a ticket, use it.
- Otherwise take the oldest ready ticket (`tickets/README.md`: `status:
  todo`, every `blocked_by` in `tickets/done/`, in no open ticket's
  `blocks`) of the current milestone (`docs/ROADMAP.md`) with `nick_input:
  none`. Say which and why.
- **An `engine#NNNN` in `blocked_by`** is a Shuyi Engine ticket. It is
  done only when it is in the engine's `tickets/done/` **and** this game's
  pin holds the commit that closed it. The pin is the version of the
  engine's crates in `Cargo.toml`, whose tag is `v<version>`, or the `rev`
  of its `[patch.crates-io]` while there is one. Check both:

  ```bash
  gh api repos/ibasho-corp/shuyi-engine/contents/tickets/done --jq '.[].name' | grep '^NNNN-'
  gh api "repos/ibasho-corp/shuyi-engine/commits?path=tickets/done/<that file>" --jq '.[-1].sha'
  gh api "repos/ibasho-corp/shuyi-engine/compare/<that sha>...<the pin's tag or rev>" --jq .status
  ```

  `ahead` or `identical`: the pin has it. `behind` or `diverged`: the
  engine ticket is done but the pin is not past it, so the ticket is ready
  and its first step moves the pin (`engine-change` §4). Not in `done/`:
  blocked.
- If the ticket's **Nick input** says *Answer first* and the design doc it
  needs doesn't exist yet in `docs/design/`, stop and tell the user which
  `00xx` ticket must be answered first. Do not guess game-design answers.

## 1b. Get the design unknowns out first

Nick's turns are expensive; a question answered late costs a full
implement → test → gates → push cycle. Before writing code:

1. List every gameplay rule the ticket needs that `docs/design/` doesn't
   settle, and every conflict you can see between the ticket, the design
   docs and the data.
2. Ask them all at once with the `ask-nick` skill, scoped to this ticket,
   before implementing. Only a rule too small to matter goes in as *the
   agent's starting rule*.
3. When Nick's reply leaves a conflict or ambiguity, ask about it
   **before** making the rest of the changes.

## 2. Start

```bash
git switch main && git pull --ff-only
git switch -c t<NNNN>-<slug>
cargo shuyi private-assets
```

The last line checks the private repository out into `private/` before
the first build, so the build and the gates read the game's files as CI
does. Without access it fails and the game builds on the public files: a
`Harness problems:` line in the PR body (AGENTS.md rule 12). Free disk
space from merged worktrees with the `shuyi-worktrees` skill if needed.

Set `status: in-progress` in the ticket frontmatter.

## 3. Implement

- **Before the first code, write the estimate** (the `engine-friction`
  skill, step 1): one sentence and a number, how many production lines
  this change *should* take with a good engine, and the comparable code
  you judged it by. A ticket with no code (docs, data, a decision) skips
  this.
- **Estimate the PR's size too** (AGENTS.md rule 10): all the changed
  lines (code, tests, docs, the ticket file, hand-written data). **Past
  about 3,500, split the ticket first** with `write-ticket`, then work the
  first piece. Until ticket 0102's `pr-size` hook exists, check `git diff
  --stat origin/main...HEAD` at each commit; past 5,000, finish the part
  that works alone and move the rest to a new ticket.
- The ticket's **Scope**, **Out** and **Acceptance criteria** are the
  contract. Its **Implementation steps** are the plan from when it was
  written: follow them where they still fit the code, and note each real
  deviation in the Completion notes.
- Respect the layers (AGENTS.md, *The layers*): rules in the pure rules
  crate, state changes only through commands, no I/O or clock outside
  the engine's app.
- Input, controls, help lines, or any text that names a key: the
  `shuyi-input` skill (never hard-code a key).
- A screen: the `shuyi-screen` skill (a view and a skin; text by key in
  `files/en.ron`, never a literal: `cargo shuyi check-text`).
- Write the tests the ticket lists: unit and property tests for the
  rules, `play.ron` scenarios and Harness tests for screens (`shuyi-test`).
- **Content from research** (AGENTS.md rule 13): facts in our own words
  and numbers, the source page named in a comment or the research notes;
  the MMO's invented names renamed (rule 14).
- **The ticket needs an engine change:** the `engine-change` skill.
- **Scope creep rule:** something else worth doing that you notice (a
  bug, a refactor, a missing feature) stays out of this PR. Create a new
  ticket with the `write-ticket` skill and mention it in the PR
  description.
- **Adding a dependency or third-party asset** (crate, font, image,
  sound): check its license against AGENTS.md rule 6 *before* using it.
  For crates, `cargo deny check licenses` must pass. For anything else,
  add a row to `THIRD_PARTY_ASSETS.md`, and its credit, in the same PR.
  Bought art lives only in the private repository (`content-change`).
- **A change to the private files or the GDD** (`private/files/`,
  `private/docs/`): the `content-change` skill.
- **A ticket that adds, removes or reshapes a game system updates the
  GDD** (AGENTS.md rule 11); read `references/gdd.md`.
- **A `tuning` ticket on a look or a number Nick judges by eye:** offer
  him a live session first (`cargo shuyi run --watch`, which reloads the
  files on disk; never required).
- A new architectural choice (a dependency with wide impact, a new
  pattern, a new file format) needs an ADR in the same PR (`write-adr`).

## 4. Verify

Run the `run-gates` skill. Everything must pass locally before you push.

A change a player sees can be checked through the MCP server's session
tools (`start`, `step`, `scene`, `frame_png`; `.mcp.json`) besides
`cargo shuyi frame-png`. Wait with `step`'s `until` on the scene's own
values and a `max_frames`, never a guessed wait. The first `start` in a
worktree builds the tool program and holds the call for the whole build.
**Never commit a picture of the game here**: the PR's pictures go in the
private repository's `docs/pictures/pr/<NNNN>/` (`content-change`), and
the PR body links them.

After the last code commit, measure the change against the estimate
(`engine-friction` step 2). Ratio = measured ÷ estimate. A finding never
blocks the ticket: fix first, or ship and follow up.

Tick each **Acceptance criterion** honestly, or say why not in the notes
and the PR. A check covers every instance the change reaches, not a
sample: each skill, file or screen the data drives.

## 5. Archive the ticket (same PR)

1. Fill in the ticket's `## Completion notes`: what was done, deviations
   from the plan, follow-up tickets created. List every
   **gameplay-affecting rule you had to decide** where the design docs
   were silent (*the agent's starting rule*), in plain words, under
   `### For the next playtest` at the end of the notes, with anything else
   left to judge by playing; a gameplay ticket with nothing for it says
   `Nothing for the playtest: <why>`. Repeat that list in the PR body, so
   Nick can agree or veto. Add one line on the GDD above that heading:
   `GDD: <part> updated` (and the private pull request), or `GDD: no
   system change`.
2. Set `status: done` and `completed: YYYY-MM-DD` in frontmatter.
3. Grep `tickets/open` for the setting, symbol or feature changed; update
   or close each ticket it makes redundant. `git mv` the ticket to `done/`.

A `feature`, `bug`, `tuning` or `content` ticket never asks Nick to look
at or play its result after merge: its tests, pictures and bots verify it.
Design questions are asked **before** building (§1b).

## 6. Commit and PR

- Commit messages: `[NNNN] imperative summary`. Facts only CI knows (run
  ids, the PR's number) go in the PR body, never a commit.
- **Ticket and ADR numbers:** check each new one against `origin/main`
  and open PRs before pushing (`write-ticket` step 2), and renumber yours
  if taken.
- Push and open a PR:
  - Title: `[NNNN] <ticket title>`.
  - **No bare `@word` in a PR title, PR body, commit message or comment**
    (AGENTS.md, *Environment*): backticks or no `@`.
  - Body (`.github/pull_request_template.md`): summary bullets, the
    acceptance criteria (checked), follow-up tickets, an `Engine
    friction:` line ("estimate N, measured M (R×), <outcome or 'under
    2×'>; signals: workaround no · third copy no · budget no", or "none:
    no code"), a `PR size:` line, a `Harness problems:` line when there
    is one, and a `Nick input:` line.
- Wait for CI. If a check fails, fix it on the same branch. Never disable
  a gate, lower a threshold, or add an `#[allow]` just to pass; if a gate
  is genuinely wrong, it is a harness problem (rule 12): a `Harness
  problems:` line and a ticket.
- **CodeRabbit reviews only on request, and only a PR that adds a file
  under `docs/adr/` and changes code** (`.coderabbit.yaml`): post
  `@coderabbitai review` once (that comment is the one place the `@` is
  meant), after the PR's last planned push, with the gates green. Never
  for any other PR, and never again after a fix push. Its comments are
  advice: fix a real one and reply naming the commit; answer a wrong one
  once with why and resolve it; file a ticket for one worth doing but not
  this ticket's. Never weaken a gate because it asked.
- When the checks are green, tell Nick the PR is ready: he merges every
  PR, and you never run `gh pr merge` or turn on auto-merge.
- A PR can merge when its checks are green and GitHub reports no
  conflict; it need not contain the latest `main`. Merge `main` into the
  branch only for a real conflict or when the PR needs something that
  landed there: every merge re-runs every check.

## Don'ts

- Don't work two tickets in one PR.
- Don't ask Nick technical questions. Decide, and write an ADR if it matters.
- Don't invent game-design answers: those come from `docs/design/`.
- Don't edit accepted ADRs; supersede them.
- Don't copy Wurmpedia's text or Melvor Idle's look (AGENTS.md rules 13
  and 15).

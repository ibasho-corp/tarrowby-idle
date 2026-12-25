# Tickets

The backlog lives here as Markdown files, as in Visions of Shuyi
([ADR-0001](../docs/adr/0001-replicate-visions-of-shuyis-process.md)).

```
tickets/
  README.md     ← you are here
  TEMPLATE.md   ← copy for new tickets (the write-ticket skill)
  open/         ← todo / in-progress / blocked
  done/         ← archived; moved here by the PR that completes the ticket
```

**One ticket = one branch = one PR.** The PR that completes a ticket moves
its file from `open/` to `done/` (`git mv`) with its Completion notes
filled in. Work no ticket doesn't name (AGENTS.md, hard rules 1 and 2).

## Numbering

`NNNN-short-kebab-title.md`. The hundreds digit is the block:

| Block | What | Notes |
| ----- | ---- | ----- |
| `00xx` | **Design decisions (Nick)** | A question with options (the `ask-nick` skill); the answer goes to `docs/design/` |
| `01xx` | Repository, process, CI | Workflows, gates, process tooling (xtask), the engine pin, agent skills and config |
| `02xx` | Rules and simulation | The pure rules crate: ticks, actions, skills' XP and levels, offline progress, saves' state, seeded randomness |
| `03xx` | Content data | Skills, items, recipes, creatures, materials as data files; importing facts from research |
| `04xx` | Screens, UI and skins | The shell (sidebar, skill pages, bank, settings), views and their skins |
| `05xx` | Art and audio | Bought packs, icons, sounds, music, credits |
| `06xx` | Balance and bots | XP and time curves, idle-simulation bots, tuning |
| `07xx` | Tools | Debug tools, data importers, editors |
| `08xx` | Release | Builds, stores, itch.io, Steam, the final title |

New tickets (bugs included) take the next free number in their block, across
`open/`, `done/` and the ticket files open pull requests add. Numbers are
never reused. Until ticket 0101's `next-id` exists, check open PRs by hand
(`gh pr list --state open --json files --jq '.[].files[].path' | grep '^tickets/'`).

A ticket's `milestone` is separate from its block: M0 setup, M1 vertical
slice, M2 all skills, M3 depth, M4 release ([`docs/ROADMAP.md`](../docs/ROADMAP.md)).

## Model and effort guidance

Each ticket's `model` line names both recommended alternatives, Claude first
and OpenAI second. Choose the model for your current harness; do not run both.

| Recommendation (`model` value) | Use for |
| ------------------------------ | ------- |
| `haiku-4.5 / gpt-6-luna` | Mechanical renames, file moves, small data edits |
| `sonnet-5 / gpt-6.1-terra` | Specified changes, existing patterns, clear bug fixes |
| `opus-5.5 / gpt-6.1-sol` | Architecture, tricky invariants, work across crates, design facilitation |
| `fable-5.2 / gpt-6-astra` | Story, dialogue, character voice, art direction |

These are Nick's paired routing preferences, not benchmark equivalence or
guaranteed availability. Use the available member of the pair, or an
explicitly chosen override. `effort` is separate: high effort on an Opus/Sol
ticket still recommends Opus/Sol.

## Frontmatter

```yaml
---
id: "0203"
title: Offline progress up to a cap
type: feature        # feature | infra | design-decision | content | bug | tuning | research | playtest
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol # choose one complete pair above
effort: high         # low | medium | high | xhigh | max
status: todo         # todo | in-progress | blocked | done
blocked_by: ["0201"] # ticket ids that must be in done/ first; engine#NNNN for the engine's
blocks: []           # optional: tickets that wait on this one
nick_input: none     # none | decision | answer-first | setup | sign-off
completed:           # YYYY-MM-DD when done
---
```

A Shuyi Engine ticket is written `engine#NNNN` in `blocked_by`. It is done
when it is in the engine's `tickets/done/` and the engine this game builds
on (`Cargo.toml`'s version, or the commit it is patched to) holds the
commit that closed it
(`work-ticket` §1). The optional `blocks` key is the other side of
`blocked_by`: a ticket that says `blocks: ["0280"]` is one of 0280's
blockers. A ticket's full list of blockers is its `blocked_by` plus every
ticket that names it in `blocks`.

## Picking the next ticket

A ticket is **ready** when `status: todo`, every id in `blocked_by` has a
file in `done/` (an `engine#NNNN`: as above), and no ticket in `open/`
names it in `blocks`. Prefer the current milestone in
[`docs/ROADMAP.md`](../docs/ROADMAP.md). Tickets that don't depend on each
other can run in parallel sessions, each in its own git worktree.

## Working a ticket

The **`work-ticket`** skill: branch `t<NNNN>-<slug>` → implement within
scope → run the gates → fill in Completion notes → `git mv` to `done/` → PR
titled `[NNNN] Title`. A PR stays under about 5,000 changed lines, so a
ticket is planned at about 3,500 or fewer and split before coding if it
won't fit. Nick merges every PR.

## Nick input legend

- `none`: no Nick involvement.
- `decision`: this ticket *is* a question for Nick (the `00xx` block, run with the `ask-nick` skill).
- `answer-first`: blocked on a `00xx` design decision.
- `setup`: Nick must create an account, a secret, a purchase or a setting; the ticket lists exact steps.
- `sign-off`: Nick plays or judges the result himself: playtests and calls
  that are his (the final title), never a gameplay ticket. A gameplay
  ticket is verified by its tests, `cargo shuyi frame-png` pictures (in the
  private repository) and the bots; what is left to judge by playing goes
  in its Completion notes under `### For the next playtest`.

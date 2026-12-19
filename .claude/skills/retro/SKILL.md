---
name: retro
description: Use when asked for a retro, a retrospective, a look back over recent PRs, or a friction or dev-time analysis. Covers many agents over the merged PRs or the codebase, skeptics verifying every finding, a report in docs/research/ and tickets for the action items. Not for one PR's review (code-review) or one engine-friction judgment (engine-friction).
metadata:
  version: "1.0"
---

# Retro

Two modes, one shape: **gather → find (many lenses) → verify (skeptics) →
synthesize → file tickets**. A finding with no numbers behind it is not a
finding.

| Mode | Asks | Report |
| ---- | ---- | ------ |
| **PRs** (default) | What went well and what went wrong in the PRs merged since the last retro? | `docs/research/retro-YYYY-MM-DD-prs-A-B.md` |
| **Sweep** | Where does dev time go that it shouldn't, across the whole codebase and history? | `docs/research/friction-YYYY-MM-DD.md` |

Ask which mode only if the request doesn't say; "retro" alone means PRs.
Run a sweep after a roadmap milestone closes or every few PR retros.

## 1. Scope

- **PRs mode:** the range starts after the last PR of the newest
  `docs/research/retro-*.md` (its file name ends `prs-A-B`) and ends at the
  newest merged PR. Without a previous retro, take every merged PR, up to
  the last ~100:
  ```bash
  gh pr list --state merged --limit 200 --json number,title,mergedAt,headRefName \
    --search "merged:>=YYYY-MM-DD"
  ```
- **Sweep mode:** the whole repository and its full git history.

Both modes read first, and hand every agent: the previous retro and sweep
in `docs/research/`, the engine-friction log (`docs/engine/friction.md`
once ticket 0103 makes it), `docs/ROADMAP.md`. An agent never re-reports
what those or `tickets/open/` already cover unless it found a deeper
cause or a much bigger scope, and then it names the ticket it extends.

## 2. Fan-out

Scale the finding agents to the range: about one reader per 7 PRs plus
the lenses below, at most 20 in all; name the count in every spawn
("agent 7 of 12"). The skeptics (§3) and the synthesizer (§4) come on
top. Invoking this skill is the request for that scale. Without
subagents, run the briefs one after another yourself.

Every agent works **read-only**: git, `gh`, grep, file reads and `wc`; no
edits, no commits and no cargo (another session may be building). The
private files may be read from `private/` to count coverage, but no agent
quotes them or copies art into its output.

### PRs mode: readers, then lenses

1. **Readers:** the range split into slices of consecutive PRs. For each
   PR: the body, the diff stat and the diff where it matters, the reviews,
   the CI runs (`gh pr view N --json ...`, `gh pr checks N`), and the
   ticket it closed. Each returns per PR: what it delivered, on or off the
   current milestone, size, follow-up fixes it needed, CI reruns and red
   runs, and anything that went notably **well**.
2. **Lenses**, each across all PRs in the range: churn and redundancy
   (work redone or undone), prioritization (milestone work vs
   self-generated work), CI cost (minutes, repeats, cancels), process
   overhead (ticket and doc lines vs code), technical design, test quality.

### Sweep mode: lenses only

One or two agents per lens (one on the code as it is, one on the git
history):

| Lens | Looks for |
| ---- | --------- |
| Content touchpoints | How many files and places one new skill, item, recipe, creature or material touches; hand-synced registries and parallel lists |
| UI touchpoints | What a new screen, action, text key or skill page takes; edits repeated per skin |
| Engine candidates | Game code that names no game concept; engine features the game never adopted |
| Built, not filled in | Systems built ahead of their content: code size vs real use |
| Process overhead | Lines of tickets, ADRs, docs and skills vs code, by week; mandatory steps per ticket |
| Tooling sprawl | xtask commands, workflows, scripts: callers, fix-up commits, duplicates of the engine's tools |
| Tests and gates | Test vs production lines, tests pinned to tuned numbers, overlapping gates |
| Hotspots | Churn × size per file, god files, fix-after-fix chains |

### What every finding carries

Title; category; **evidence** (paths with line counts, commit or PR
numbers, grep counts); **cost** in dev time ("every new skill touches 9
files"); proposal; size S/M/L; whether it needs Nick (a game-design
question goes through `ask-nick`, never decided here); the open ticket
that already covers it, if any.

## 3. Verify

One skeptic per lens (or per group of related findings). Each re-measures
the evidence and tries to refute it, then gives a verdict: **confirmed**,
**weakened** (with the corrected scope), **refuted** (dropped), or
**already covered** (becomes an amendment of that ticket). Default to
weakened or refuted when the evidence is vague.

## 4. Report

One synthesizer merges the verified findings and writes the report: how
it was run (mode, range, agent counts, verdict counts); a 4–6 bullet
headline; the action items (proposed ticket, priority, size, Nick?,
verdict, the ticket it became); what went well; a short section per root
cause; the full detail; and the dropped findings with why. Plain words
and numbers: Nick reads it and doesn't review code. No bare `@word`
anywhere (it goes on GitHub).

## 5. Tickets

- Check the previous retro's tickets: which are done, open or superseded.
  Supersede or close a ticket carried once; don't amend it again.
- File every action item that survived, grouped into a few buckets; small
  items of one bucket that touch the same files become one ticket.
- **A rule out for each rule in.** A retro that adds a rule to
  `AGENTS.md`, a skill or `tickets/README.md` removes or shortens one, and
  when a rule becomes a lint its prose goes.
- New work → `write-ticket`; covered → amend the open ticket and say so;
  a design question → a `00xx` ticket for `ask-nick`, never an answer.

Then open **one PR** with the report and the tickets on a branch of its
own; its body leads with the headline and the action-item table.

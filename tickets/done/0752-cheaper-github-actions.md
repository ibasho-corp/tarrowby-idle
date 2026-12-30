---
id: "0752"
title: Cheaper GitHub Actions
type: infra
milestone: M4 Release
model: opus-5.5 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-30
---

# 0752 — Cheaper GitHub Actions

## Context

Development goes on after 1.0 in a private repository, where Actions minutes
cost money and each job bills a whole minute. Nick asked for CI as cheap as
possible before then.

## What was done

- **A newer push to a pull request cancels its older CI run.** Runs on `main`
  and releases never cancel each other.
- **`ci-result` is red on a cancelled run.** It used to pass, with a notice,
  when a newer commit had replaced the run's. A commit that wasn't checked is
  now never green. The script no longer asks GitHub anything, so the job lost
  its `pull-requests: read`. It has tests (`scripts/ci-result.test.sh`).
- **`deny`, `machete`, `typos` and `zizmor` are steps of one job, `checks`**,
  which `ci-result` needs: they block a merge now. Each runs even when one
  before it failed. `security.yml` keeps them, called by `ci.yml`, and still
  runs weekly for new advisories.
- **zizmor's findings fail its step.** They only went to the Security tab
  before, and the job was green whatever it found.
- **The `sonar` job is gone**: it only skipped. Ticket 0105 says what
  bringing it back takes.
- **`GATES_RUNNER`**, a repository variable, names the runner of `gates` on a
  private repository. It does nothing on a public one, and isn't set.
- `docs/releasing.md` has the checklist for the day the repository goes
  private: under $100 a month (Nick, 2026-12-30), on a cheaper hosted runner,
  with his own PC only as a fallback.

## What it saves

Counted on the runs of pull request 0673 and of `main` after it, each job
rounded up to a minute:

| | Before | After |
| - | ------ | ----- |
| `ci.yml` and `security.yml`, a pull request's push | 45 | 42 |
| CodeQL, a pull request's push | 10 | 0 once private |
| CodeQL and Scorecard, a push to `main` | 11 | 0 once private |
| A run that a newer push replaces | about 40 for `gates` | what it ran until then |

`gates` is nearly all of the rest: only `GATES_RUNNER` makes that cheaper.

## Acceptance criteria

- [x] No gate is weaker: every check that ran still runs, and four more block
      a merge.
- [x] `ci-result` fails on a failed and on a cancelled job.
- [x] Actions stay pinned by commit, and no job gained a permission.
- [x] zizmor, actionlint, typos, `check-leaks` and `check-skills` pass.
- [x] The GDD part this changes is updated, or the ticket changes no game
      system (this one changes none).

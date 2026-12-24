---
id: "0605"
title: The game's suite takes a twelfth of the CPU time
type: tooling
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0605 — The game's suite takes a twelfth of the CPU time

## Context

One run of the integration suite `it` (276 tests) took 203 s and 1,992 seconds
of CPU time on 24 cores, and several worktrees ran it at once. Measured alone:

| Build | Threads | Wall | CPU |
|---|---|---|---|
| as it was | 24 | 203 s | 1,992 s |
| as it was | 1 | 801 s | 781 s |
| the game's own code at `opt-level` 1 | 1 | 285 s | 273 s |
| at 2 | 1 | 263 s | 252 s |
| at 2, content built once, no heap count | 4 | 49 s | 165 s |

## Nick input

`None.`

## Scope

**In:** the game's own crates built at `opt-level` 2 in dev and test builds; the
same content files built once in a process; the suite once at a time.

**Out (do not do):** fewer seeds, hours or frames in any test.

## Acceptance criteria

- [x] No test is taken out, ignored or checks less.
- [x] A content is built again when a file changes, and a file that isn't text
  is told of each time.
- [x] Each game keeps a content of its own, by which its skin is chosen.

## Notes

- The engine's debug builds count each allocation in counters that all threads
  share (`shuyi_alloc_count`): 4 threads took 89 s of CPU time where one took 43.
  `--cfg shuyi_no_heap_count` turns that off; the local setup passes it, since
  changing it here would take the heap out of `cargo shuyi perf` for all.
- A frame of the shell takes about 2.1 ms at `opt-level` 2, of which painting is
  0.6: building the whole view each frame is the next thing to look at.

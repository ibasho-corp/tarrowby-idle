---
id: "0522"
title: No public file quotes a private table
type: infra
milestone: M1 Vertical slice
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0522 — No public file quotes a private table

## Context

`cargo shuyi check-leaks` looks for quotes of the private scripts and maps. It
reads neither the private content tables nor the private texts
(`private/files/content/`, `private/files/text/`). The architecture planned a
test for them ([`docs/architecture.md`](../../docs/architecture.md) §14, *Leaks*)
that was never written, so nothing would notice a recipe pasted into this
public repository. The engine's own answer is only proposed (engine#4052).

## Nick input

None.

## Scope

**In:**
- A test that, with `private/` checked out, fails when a tracked file here holds
  a run of 60 characters of a private content or text file, and names the two
  places, never the text.

**Out (do not do):**
- Pictures and sounds; changing `check-leaks` (the engine's).

## Implementation steps

1. `crates/game/tests/it/leaks.rs`: `git ls-files`, a set of hashes of the
   private files' runs, the first match of each file.
2. Skip runs that the public files need too (a RON heading, a licence).

Estimated size: about 150 changed lines.

## Acceptance criteria

- [ ] A private line pasted into a public file fails the test, by its place alone.
- [ ] Without `private/` the test passes and does nothing.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: the matcher on made-up texts.

## Completion notes

*(Filled in by the session that completes the ticket.)*

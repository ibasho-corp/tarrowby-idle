---
name: write-ticket
description: Use when work turns up outside the current ticket's scope, when Nick reports a bug, concern or feedback after playing, or for a new feature or content batch. Covers creating a ticket file in tickets/open/ from the repo template. Not for working a ticket (work-ticket) or for an engine ticket (engine-change).
metadata:
  version: "1.0"
---

# Write a ticket

Tickets must be good enough that a model from the recommended pair can
complete them without asking questions.

## Steps

1. **Pick the block** (`tickets/README.md`): the hundreds digit is the kind
   of work. Bugs go in the block of the system they're in (an offline
   progress bug → `02xx`, a recipe's data → `03xx`).
2. **Pick the number:** the next unused number in that block across
   `tickets/open/`, `tickets/done/`, `origin/main` *and* the ticket files
   open pull requests add (two sessions building side by side can file the
   same number). Until ticket 0101's `cargo xtask next-id ticket <block>`
   exists:
   ```bash
   git fetch origin
   git ls-tree --name-only -r origin/main tickets/ | grep -o '/0[0-9]\{3\}-' | sort | tail -3
   gh pr list --state open --json files --jq '.[].files[].path' | grep '^tickets/'
   ```
3. Copy `tickets/TEMPLATE.md` to `tickets/open/NNNN-short-kebab-title.md`.
   Keep a bare `@word` out of the `title:` (it becomes the PR title, where
   GitHub reads it as a mention of a user).
4. Fill in **every** section:
   - **Context:** why this exists; link ADRs, design docs, the ticket or
     PR that discovered it. A content ticket names the research it comes
     from (AGENTS.md rule 13: its source pages, never copied text).
   - **Nick input:** `None.` / *Answer first* (name the `00xx` ticket) /
     *Setup* (exact clicks) / *Decision* (a design question asked before
     building). **Never a check after merge** on a feature, bug, tuning or
     content ticket: say how it is verified instead (tests, `play.ron`
     scenarios, `cargo shuyi frame-png` pictures in the private
     repository, the bots), and that what is left to judge by playing goes
     under `### For the next playtest` in the Completion notes.
   - **Scope — in / out:** be explicit about what NOT to do.
   - **Implementation steps:** the plan as you see it now: the files,
     types and functions the work likely touches, numbered where the order
     matters. Assume the reader knows Rust but not this codebase. A
     ticket that adds a screen states its **expected size** there:
     production lines, and the comparable code it is judged by (the
     `engine-friction` estimate starts from it).
   - **Acceptance criteria:** checkboxes, each objectively verifiable (a
     test name, a command's output, a visible behaviour).
   - **Tests required:** unit and property tests for the rules crate,
     `play.ron` scenarios and Harness tests for screens.
   - A ticket that adds, removes or reshapes a game system names, under
     **In**, the GDD part it updates (`private/docs/gdd/`, AGENTS.md rule
     11). A tuning, bug, content or tooling ticket doesn't.
   - A ticket that names a thing of the source MMO renames its invented
     proper nouns (AGENTS.md rule 14), or leaves the name to a `00xx`
     decision.
   - Model and effort per `tickets/README.md`: copy a complete
     Claude/OpenAI pair, never a category or a mismatched pair.
   - `blocked_by`: every ticket whose output this one needs.
5. Keep it small: one PR's worth of work, **planned at about 3,500 changed
   lines or fewer**, so that it stays under the limit of about 5,000 when
   it runs over (AGENTS.md rule 10). Count code, tests, docs, the ticket's
   own file and hand-written data (`.ron`); not generated or binary files.
   Split a bigger one now, by a part that works alone: the first piece
   keeps the number and the next are `blocked_by` it. A content batch
   (fifty recipes) splits by skill or by tier.
6. **Check the chain** (below) before you finish.

## Check the dependency chain

A ticket is picked up when every id in `blocked_by` is in `tickets/done/`
and no open ticket names it in `blocks`, so a missing id means a session
starts work it can't finish. For every ticket you write or change:

- **Each open ticket the text names** is one of three things, and the
  ticket says which:
  - *needed first* (its files, types, data, decision or bought assets are
    used) → it is in `blocked_by`;
  - *either order works* → the text says what to do in each case;
  - *not this ticket's job* → it is under **Out**.
- **Look the other way too.** Search `tickets/open/` for tickets that
  need what the new one builds or decides, or that the new one makes
  wrong (`grep -rn "<id or feature name>" tickets/open docs/ROADMAP.md`),
  and update their `blocked_by` and text in the same PR.
- **Nothing waits on nothing.** If a ticket waits for a decision, a
  purchase or a setup step, a ticket for that exists and is in
  `blocked_by`. Use `status: blocked` only together with a `blocked_by` id
  or a written reason that names who unblocks it.
- **"Before X" and "after X" are dependencies.** "Do this before the
  release" means X's ticket is blocked by this one.
- Until ticket 0101's `cargo xtask ticket-lint` exists, check the
  frontmatter by eye against `tickets/README.md`.

## Turning Nick's playtest feedback into tickets

Nick reports bugs and concerns in plain language after playing. For each item:

- **Bug** (something is wrong): `type: bug`. Include exact repro steps
  (what was trained, for how long, online or offline), expected vs actual,
  and require a failing test that reproduces it before the fix. If the
  report is ambiguous, ask Nick *one* concrete question.
- **Feel or balance** ("woodcutting is too slow", "the bank is cramped"):
  `type: tuning`. Name the data values to change and propose new values.
- **Design change** ("I want smithing to work differently"): write a
  `00xx` decision ticket first, then implementation tickets blocked by it.

Reply to Nick with the list of ticket numbers and one-line titles created.

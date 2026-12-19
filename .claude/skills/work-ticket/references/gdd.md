# Update the game design document

Read from `work-ticket` §3 when a ticket adds, removes or reshapes a
game system (AGENTS.md rule 11).

**What counts:** a new skill, mechanic, mode or rule set, one removed or
replaced, a rule changing shape, a new screen family or a big change to
one, a decision in `docs/design/` that changes a system, a change of
direction (platforms, the look, monetization). The test: would the GDD's
text now be wrong about how the game works, not just out of date by a
number? Tuning a number, a fix, a refactor, engine or tooling work,
wording, one screen's layout or a color, and content inside a system (one
more recipe, one more creature) leave it alone.

**Where:** `private/docs/gdd/` in the private repository's checkout
(`cargo shuyi private-assets`). Its `README.md` says which part covers
what and how to write it; until a ticket seeds it, the first system
change writes that README and its first part. Write the game's rules,
in our own words, never Nick's quotes or a source's prose.

**Land it** like any private change (`content-change`: the private pull
request, then this PR's move of `private.rev`).

**Without access** to the private repository: a `Harness problems:` line
in the PR body (AGENTS.md rule 12), and a ticket for the GDD update
(`write-ticket`).

The ticket's Completion notes carry one line on it (`work-ticket` §5):
`GDD: <part> updated` (and the private pull request), or `GDD: no system
change`.

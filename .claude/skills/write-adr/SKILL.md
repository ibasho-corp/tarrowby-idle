---
name: write-adr
description: Use when a ticket introduces a new pattern, file format, widely-used dependency or crate, or changes or supersedes an existing ADR. Covers recording a technical decision as an ADR in docs/adr/. Not for game-design decisions, which are Nick's (ask-nick).
metadata:
  version: "1.0"
---

# Write an ADR

1. Next number: the one after the highest in `docs/adr/` on `origin/main`,
   here and in the ADRs open PRs add (two sessions can both take the same
   number). Until ticket 0101's `cargo xtask next-id adr` exists, check
   the open PRs by hand:
   ```bash
   gh pr list --state open --json files --jq '.[].files[].path' | grep '^docs/adr/'
   ```
2. Copy `docs/adr/0000-template.md` to `docs/adr/NNNN-kebab-title.md`.
3. Fill in Context (facts and forces), Decision (concrete enough to follow
   without guessing), Consequences (good and bad), Alternatives considered
   (each with why it lost).
4. Add a row to the table in `docs/adr/README.md`.
5. **Superseding:** never rewrite an accepted ADR's decision. Write the new ADR,
   then change only the old one's `Status:` line to
   `Superseded by ADR-NNNN` and update both rows in the index.
6. Include the ADR in the same PR as the ticket that needed it.

Game-design decisions (anything a player would notice as "how the game works")
are **not** ADRs. They belong in `docs/design/` and must come from Nick via the
`ask-nick` skill.

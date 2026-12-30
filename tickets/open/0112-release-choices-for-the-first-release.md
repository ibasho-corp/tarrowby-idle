---
id: "0112"
title: Release choices: where the first release publishes
type: research
milestone: M4 Release
model: sonnet-5 / gpt-6.1-terra
effort: low
status: todo
blocked_by: []
nick_input: decision
completed:
---

# 0112 — Release choices: where the first release publishes

## Context

The template's `release.yml` and `export.yml` already do what Visions of Shuyi built
by hand: per-target packages from a tag, sealed with
`PRIVATE_ASSETS_KEY`, a GitHub Release that stays a draft unless the
repository variable `PUBLISH_ON_GITHUB` is `true`, debug files in a
`<tag>-debug` draft, and itch.io pushes with the variable `ITCH_GAME` and
the secret `BUTLER_API_KEY`. Visions chose no GitHub Release at all. The
choice is Nick's, and only matters at the first release.

## Nick input

**Decision**, before the first tag:
1. GitHub Releases: draft only, or public (`PUBLISH_ON_GITHUB`)?
2. itch.io: which project (`ITCH_GAME`), and from which release on?
3. The final title (the placeholder is held in `shuyi.ron` and the
   `title.name` key, AGENTS.md rule 14): a `00xx` or `08xx` ticket of its
   own if not decided here.

4. **Before any store page or store upload**, in this order (Nick,
   2026-12-22: the repository goes private before a store release, not
   earlier):
   1. Work out what Actions uses on a private repository: the minutes a
      month's pull requests use now, by runner (Windows and macOS minutes
      count for more), against what the plan includes, and which free checks
      a private repository loses (CodeQL, rulesets). Tell Nick the figure.
      The steps of the day itself are in `docs/releasing.md`, *The day the
      repository goes private*.
   2. Nick makes the game's repository private and updates its description.
      Both are his settings, never an agent's. Suggested description:
      "Tarrowby Idle, an idle game about a workshop: gathering, crafting and
      cooking by lamplight."
   3. More release steps are in the private repository's `docs/research`.

## Scope

**In:**
- Ask with `ask-nick`; record the answers in `docs/design/release.md`;
  set nothing in the repository's settings (Nick does, with the steps
  written in the doc).

**Out (do not do):**
- Pushing a tag.

## Implementation steps

1. Ask; record; write the setup steps, with the steps before a store (above).

Estimated size: about 100 changed lines.

## Acceptance criteria

- [ ] `docs/design/release.md` records the answers and the setup steps.
- [ ] Before a store page or upload: what Actions uses is known, Nick has
      made the repository private and updated its description, and the
      release steps in the private repository's `docs/research` are done.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (this one changes none).
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- None.

## Completion notes

*(Filled in by the session that completes the ticket: what was done, deviations,
follow-up tickets created, notes for Nick.)*

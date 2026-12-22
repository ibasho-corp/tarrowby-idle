---
id: "0007"
title: The app id, the save folder and a title shortlist
type: design-decision
milestone: M4 Release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: decision
completed: 2026-12-21
---

# 0007 — The app id, the save folder and a title shortlist

## Context

The title is a placeholder held in one variable (`shuyi.ron`'s
`app.name`, AGENTS.md rule 14); Nick said it will not be the final title
and that titles get brainstormed before launch. The app id and the save
folder must be final before any build is handed out, because changing
them later loses players' saves. Ticket 0113 already moves them to
neutral placeholders that don't depend on the title
([`docs/architecture.md`](../../docs/architecture.md) §16, §17 D06;
[`docs/design/naming.md`](../../docs/design/naming.md)).

**Work proceeds on the default:** placeholders stay, 0113 makes them
neutral, the title stays a variable.

## Nick input

**Decision**, before the first build that leaves Nick's hands (the itch
playtest page, ticket 0108):

### What should the game be called?

A shortlist of 6–10 original titles, none using the source MMO's or
Melvor's names, checked against store search and a trademark search
(done by the agent, listed with the results). Styles to pick between:

**A. A place name — like Stardew Valley or Valheim**: a homestead or a
valley the player settles.
**B. A craft word — like Factorio or Kittens Game**: what the player does
("hearth", "anvil", "timber").
**C. A "<something> Idle" name — like Melvor Idle or Idle Clans**: says
the genre at once; crowded on stores.

**My recommendation:** A — it gives the homestead fantasy a name and
stands apart from the "<X> Idle" crowd. The default meanwhile: keep the
placeholder.

### Should the app id and save folder take the final title?

**A. Neutral and permanent — ticket 0113's default** (`com.ibasho.idle`,
save folder `ibasho-idle`): never changes, so the title can change any
time.
**B. Named after the final title**: tidier, but only once the title is
fixed, and fixed forever after.

**My recommendation:** A.

**Or describe your own.**

## Scope

**In:**
- Research and present the shortlist; ask; record in
  `docs/design/naming.md`; update `docs/design/README.md`.
- If a title is chosen: change `shuyi.ron`'s `app.name` and `web.title`
  and the `title.name` key only (the one place, rule 14); run `cargo
  shuyi app-info`.

**Out (do not do):**
- Store pages, trademark filing (0112 and Nick).

## Implementation steps

1. Build the shortlist (store and trademark search results per title).
2. Ask; record; apply the title in its one place if chosen.

Estimated size: about 100 changed lines.

## Acceptance criteria

- [x] `docs/design/naming.md` records the shortlist, the answer, and the app id and save folder decision.
- [x] The title, if chosen, appears only in its one place (`title_once.rs` test once it exists).
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- None beyond the gates.

## Completion notes

Decided with Nick in chat, 2026-12-21: "Tarrowby Idle", after three rounds of
names. App id and save folder take the title's name (option B). The answer
and what was checked are in `docs/design/naming.md` section 1; ticket 0113, in the
same pull request, applied it.

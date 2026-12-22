---
id: "0113"
title: Neutral crate name, app id and save folder before any build is handed out
type: infra
milestone: M1 Vertical slice
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-21
---

# 0113 — Neutral crate name, app id and save folder before any build is handed out

## Context

AGENTS.md rule 14: the word "Wurm" never appears in shipped text or asset
names, and the title is a placeholder. `shuyi new` named the crate and
binary `wurmvor-idle`, the app id `com.ibasho.wurmvor` and the save
folder `wurmvor` (`shuyi.ron`'s `app`, `game`, `web`; `Cargo.toml`;
`.cargo/config.toml`'s `shuyi` alias; `release.yml`'s `CRATE`;
`.devcontainer/devcontainer.json`). The binary's name and the save
folder ship to players, and the app id must never change once a build is
handed out (`shuyi.ron`'s own comment), so they change before the first
playtest build leaves Nick's hands (0108). The repository names
(`wurmvor-idle`, `wurmvor-idle-assets`) are not shipped and stay.

## Nick input

None: a neutral name the title doesn't depend on (`idle-game`,
`com.ibasho.idle`, save folder `ibasho-idle`), not a title proposal.
If Nick has chosen the final title by then, use it instead.

## Scope

**In:**
- Rename the crate and binary, the app id and storage, and every place
  that names them; `cargo shuyi app-info`; `Cargo.lock`.
- `the_private_files_are_the_checkouts`' hint (`cargo clean -p …`) and
  AGENTS.md follow.

**Out (do not do):**
- The title text (`title.name`, `app.name`): the final title is Nick's.
- Renaming the GitHub repositories.

## Implementation steps

1. `grep -rn wurmvor` outside `.git/` and `target/`; change each hit that
   ships or builds; leave the repository URLs.
2. Run the full gates; `cargo shuyi check --target all`.

Estimated size: about 80 changed lines.

## Acceptance criteria

- [x] `grep -rni wurm` finds no hit in a file that ships or names a shipped file (crates, `shuyi.ron`'s `app` and `web`, the release workflow), only repository URLs and docs.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (this one changes none).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- The existing app-info and scenario tests pass after the rename.

## Completion notes

Nick chose the title while this was open ("we can use Tarrowby Idle and u can
swap it all over incl repo name & readme etc", 2026-12-21), so the names are
the title's, not neutral ones: crate and binary `tarrowby-idle`, rules crate
`tarrowby-idle-rules`, app id `com.ibasho.tarrowby`, save folder `tarrowby`.

Beyond the scope, at Nick's word: the title text, the README, the name in
`LICENSE` (its terms are unchanged), and the GitHub repositories, now
`tarrowby-idle` and `tarrowby-idle-assets` (GitHub redirects the old
addresses). `sonar-project.properties` follows; no SonarCloud project existed.

Left as history: done tickets, the build plan, `engine-notes.md`. The
`D:/wurmvor-idle` paths in the `engine-change` skill are Nick's folder, which
keeps its name. Saves made by earlier local runs stay in the old folder and
aren't read.

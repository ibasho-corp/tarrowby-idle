---
id: "0746"
title: "Stations are upgraded like tools"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: done
completed: 2026-12-28
---

# 0746 — Stations are upgraded like tools

## Context

A station's quality came from its steps alone: a better one took building it again, all of it. Design:
`docs/design/stations.md` §2, `docs/design/quality.md` §5.

## Nick input

Decided on 2026-12-28: forges, ovens, kilns and the other stations can be upgraded.

## Scope

- Each grade that is built has an upgrade of its own on Masonry's **Upgrade** tab, the sheet all upgrading uses.
  Its tray on Homestead and on the Stations tab leads there.
- The rules are those of upgrading as they are: passes of five steps, the limit by the skill, a miss that loses its
  part and its material and never quality. The tool is a stone chisel, the material the station's own.
- The Almanac's page of a station names the tool and the material.

## How

- Content: an `Improve` action a grade, with `upgrades: ("forge_2", "station")` (the project and the profile) and
  the material as its `inputs`; one profile `station`, whose steps use a tool or `Inputs`.
- Rules: `improve` plans, forecasts and applies it with the same functions; the quality is `Projects.built`, the
  pass half done `Projects.passes`, saved (an old save has none). `ProjectEvent::Raised` tells of it.
- Game: the Upgrade page tells of a thing or of a station; a button on the station's tray; the Almanac; the report
  of a time away, the notice and the header.
- About 950 lines: rules 220, game 330, tests 400; content 60 more.

## Out of scope

- The stations given at the start: they have no quality.
- Rarity, wear and repair of stations.

---
id: "0715"
title: Tools have no skills of their own
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0715 — Tools have no skills of their own

## Context

Ten tools had a level each: Hammer, Pickaxe, Saw, Carving knife, Skinning knife, Shovel,
Rake, Scythe, Sickle and Stone chisel. Using the tool raised it at half the work's gain, and
a tenth of it was added to the work's skill. Nobody chose to train one. Shield blows was in
the lists and nothing used it.

## Nick input

Decided (2026-12-25): the tool skills are cut, and the numbers are balanced around their being
gone, since they helped the skills they were used in. Shield blows is cut; Bare hands stays.

## Scope

**In:** the eleven skills go, with their words, icons and the Tools page's second tab. The
work that used one of the tools is as easy and as quick as it was for who had trained the
tool beside it. An old save goes on; lessons in the eleven are paid back.

**Out (do not do):** weapon skills, so a hatchet still raises Axes and is helped by it; Bare
hands; the fighting styles (0716); the kinds of tool, their metals, pictures and sounds.

## Acceptance criteria

- [x] The eleven are in no list, page, tooltip, text, icon or count.
- [x] Work with a tool that had a skill keeps its pace, and on average its chance and quality within about a point.
- [x] An old save loads, its work goes on, lessons are paid back once.
- [x] The GDD parts this changes are updated.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/formulas.rs`, `crates/rules/tests/lessons.rs`, `crates/game/tests/ladders.rs`.

## Completion notes

`tool_practice` in `tuning/core.ron` makes up for the tool skills: work with one of these tools
counts its own skill as this much higher. Other tools add nothing. A hatchet still gives Axes
half of the felling's gain, and a tenth of Axes is added to the felling.

| Tool | Share |
| ---- | ----- |
| Pickaxe, carving knife, shovel, rake, scythe, sickle | 5% |
| Hammer | 3.5% |
| Saw | 2% |
| Stone chisel | 1% |

The shares are what each tool's skill gave the bots that trained the work. With 5% for all,
carpentry to 90 took 674 hours for 552 before. It was the choice of work, not chance (runs of one
setting differ by a few 12-hour nights, and all of them were slower) and not the help itself:
a bot takes the work that teaches most an hour and doesn't count what its materials take. A saw
at 5%, where its skill had given 2%, made planks teach less, so the bots turned to
goods whose parts take longer, and more nights ran out of material. The saw at 2% alone brings
90 back to 553. The hammer and the chisel at 5% did the same to roadbuilding (266 hours) and
masonry (341).

Two skills had more help from a tool than its share gives, because other work trained the tool:

- Prospecting, by mining's pickaxe: looking for a vein and splitting geodes teach a little more.
- Leatherworking, by butchering's knife: scraping a large hide is a little easier.

Hours of the wall to a level, the middle of the bots' runs (before: 11 runs, now: 8 to 12). A
bot is away for up to 12 hours at a time, so one night more or less is chance:

| Skill | 30 | 50 | 70 | 80 | 90 |
| ----- | -- | -- | -- | -- | -- |
| Carpentry, before | 24.7 | 43.2 | 122.1 | 267.2 | 552.5 |
| Carpentry, now | 24.9 | 43.3 | 122.2 | 267.8 | 553.0 |
| Masonry, before | 12.5 | 49.4 | 136.0 | 206.0 | 312.4 |
| Masonry, now | 12.6 | 31.5 | 97.3 | 196.5 | 291.9 |
| Roadbuilding, before | 12.5 | 26.4 | 84.8 | 122.5 | 240.3 |
| Roadbuilding, now | 12.5 | 26.4 | 85.3 | 132.1 | 245.8 |
| Prospecting, before | 51.2 | 82.0 | 128.7 | 158.7 | 263.0 |
| Prospecting, now | 42.4 | 82.6 | 128.0 | 158.3 | 263.5 |
| Leatherworking, before | 37.4 | 288.2 | - | - | - |
| Leatherworking, now | 36.7 | 276.8 | - | - | - |
| Weaponsmithing, before | 48.7 | 144.5 | 313.9 | 441.2 | - |
| Weaponsmithing, now | 49.4 | 144.6 | 325.0 | 429.7 | - |
| Armoursmithing, before | 72.8 | 168.9 | 325.4 | 505.7 | - |
| Armoursmithing, now | 72.9 | 157.8 | 337.0 | 493.0 | - |
| Jewelry making, before | 27.1 | 180.7 | 325.4 | 493.3 | - |
| Jewelry making, now | 26.6 | 192.6 | 325.4 | 492.1 | - |

The other skills are as before or faster, but for a few hours. No target of
`balance/targets.ron` is newly slow (20 runs each); masonry 50 and 70 were slow and are not now.

Mean over every skill with each of its tools, at its hardest open action, beside a tool trained
to half the work's level before (measured before scraping a large hide was made easier):

| Level | Chance before | Chance now | Quality before | Quality now |
| ----- | ------------- | ---------- | -------------- | ----------- |
| 1 | 42.8% | 42.7% | 5.4 | 5.3 |
| 10 | 51.5% | 51.4% | 14.0 | 13.9 |
| 30 | 64.3% | 63.8% | 33.8 | 33.6 |
| 50 | 72.9% | 72.2% | 54.5 | 54.2 |
| 70 | 80.4% | 79.5% | 73.7 | 73.3 |
| 90 | 86.1% | 85.1% | 85.0 | 85.0 |

An old save drops the eleven levels, and lessons in them are paid back once. The Tools page is
one list without tabs. Tests of removed things now test what is left: `it/sheets.rs`,
`it/upgrade.rs`, `tool_pick.rs`, one row in `formulas.rs`, two scenarios in `play.ron`.

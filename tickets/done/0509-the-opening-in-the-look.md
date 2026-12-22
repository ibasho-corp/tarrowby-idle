---
id: "0509"
title: The title, the away report and the first ten minutes in the look
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0505"]
nick_input: none
completed: 2026-12-21
---

# 0509 — The title, the away report and the first ten minutes in the look

## Context

The look and the shell are in (0504, 0505). What a player meets first is
still bare: the title is a word in a box, a new world says nothing of what
to do, and the away report is a plain list. Nick's goal is a demo that is
playable and beautiful ("I want it to look beautiful").
[`progression.md`](../../docs/design/progression.md) §1 and §2 already ask
for a one-line guide that never blocks, and for a first ten minutes with
something in every one of them.

## Nick input

`None.` The guide is `progression.md`'s; the look is `look.md`'s. Both stay
proposals he confirms or changes in his own time.

## Scope

**In:**
- The title: a painted place that moves a little, the name from its key,
  the menu and its question in the kit.
- The guide: one small goal at a time, from what the world has done, which
  a click opens the page of and a click puts away.
- The away report: what was gained first, with its pictures.
- The slice's stand-in numbers tuned so the first ten minutes have
  something in every one; the slice's creatures and places under names of
  our own; numbers noted as taken from the source MMO replaced with ours.

**Out (do not do):**
- The bodies of the skill pages, the bank, the shop, combat (their own
  polish tickets).
- Rewards for a goal: that is a rule, and a design question.

## Implementation steps

1. The title's art by a script in the private repository, beside the kit's.
2. `skin::glyph::title` paints `TitleView`; `title.rs` keeps its logic.
3. `shell::guide`: the goals and the view; its painter; a hit.
4. The away report's view gains icons and its summary parts; its painter.
5. The numbers, measured by a test that plays the opening.

Expected size: about 700 production lines (the shell's modal and pause
painters are the comparison).

## Acceptance criteria

- [x] The title shows its art, and reads on the public files too.
- [x] A new world shows its first goal; every goal can be done in order by
  clicks from a fresh start, and a test does so.
- [x] A test plays the first ten minutes by the guide and finds something
  gained in every one of them.
- [x] The away report leads with what was gained, an icon to each row.
- [x] No creature or place of the slice has the source MMO's name for it.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: the goals' order and progress; the report's view.
- Integration: the guide through the Harness; the opening's pacing; the
  title's hits and words; `play.ron` scenarios.

## Completion notes

Done as scoped. In passing:

- The away report counts stacked things as made (0409, closed with this).
- The largest modal is 34 rows, from 26: the report alone uses it.
- The gains no longer rise over an open modal, where its title now is.
- The note is pinned to the sidebar, on every page. At the foot of the
  page it lay over the repainted cards' facts, the bank's last rows and the
  fight's spoils (0506 to 0508).
- What is said of quality says "quality": the source MMO's "QL" is gone from
  the toasts and the away report.
- Lifted from the source MMO and replaced: the sweet spot's formula, now
  `0.65 x skill + 30`; the crits' numbers, now 7% and 160%; the four
  creatures' and the area's names. Ids are unchanged, so saves are.
- Still the source MMO's, and not this ticket's to change: the four coins
  (`economy.md`), and characteristics that start near 20.
- The title's art needs the private repository's branch of this ticket;
  without it the title stands on dark hide.

GDD: 01 (the sweet spot), 03 (the first area's names) and 05 (the guide)
updated, in the private repository's branch.

### For the next playtest

- **The guide's goals**: a crate from the tree to the coin, bank slots, a
  first fight, pine, tin, a knife blade, then "leave the lamp burning". No
  goal gives a reward.
- **Starting skills** just under a whole number (Woodcutting and Mining
  4.93, Carpentry 4.97, Smithing and Blacksmithing 2.98), so the first work
  of each kind crosses one and opens something.
- **Easier first crafts**: iron, nails, the crate and the knife blade ask
  less skill; the crate takes 14 s and is worth 20c at quality 50 (30i
  before), so selling the first one pays about two copper.
- **Less rest and wear while gathering**: 0.6 stamina an attempt (1.5 and 2
  before), a full rest in two minutes (four), tools wear at 0.008 (0.02):
  three of 0603's rows. Its trader's tools and its faster novice curve are
  Nick's to decide (0603, 0009) and are not here.
- **Names**: barn rat, acorn boar, cinder wolf, moss bear, the dusk eaves,
  the lantern cart; gathering cards name the tree or the vein.

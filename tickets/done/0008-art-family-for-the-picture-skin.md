---
id: "0008"
title: The art family for the picture skin
type: design-decision
milestone: M1 Vertical slice
model: fable-5.2 / gpt-6-astra
effort: medium
status: done
blocked_by: []
nick_input: decision
completed: 2026-12-21
---

# 0008 — The art family for the picture skin

## Context

Nick asked for bought itch.io packs (his library or bundles on a big sale
with broad coverage). The game paints with a glyph skin now; the picture
skin (0501, moved into M1 with the first art drop, 0502; T48 in
[`docs/plan/build-plan.md`](../../docs/plan/build-plan.md))
swaps sprites per icon id from the private repository and falls back to
glyphs ([`docs/architecture.md`](../../docs/architecture.md) §13.6, §17
D07; [`docs/design/ui.md`](../../docs/design/ui.md)). The research behind
the options (what Nick owns, what is on sale, prices, licenses) is in the
agent's art research notes, which move to the private repository's
`docs/` with the art.

**Work proceeds on the default:** the glyph skin until 0502; the code
doesn't depend on the family, only on icon ids.

## Nick input

**Decision** (a purchase is Nick's to make):

### Which art family should the icons and frames come from?

**A. Raven Fantasy Icons, full collection — one consistent pixel family** *(default)*
About 8,000 pixel icons at 16/32/64 px in one palette (ores, ingots,
logs, planks, leather, cloth, fish, crops, herbs, tools, monster drops,
skill icons) plus two matching UI kits; matches the Raven tilesets Nick
already owns. Seen at $35.50 for 47 products (79% off), **ends
2026-12-21 02:59 UTC**. Commercial use, no attribution required, no
redistribution. Optional add-on: the HD collection ($25, same end) for
large detail icons.

**B. Kenmi's cute fantasy icons bundle — a bright, cute look like Stardew Valley's items**
About 7,000 icons at 16/32/64 px for $10 (71% off, ends 2027-01-05); huge
item depth; no fishing pack yet; a cuter style that pairs with Nick's
cute packs rather than the Raven tilesets.

**C. Only what Nick already owns**
No purchase; coverage gaps (many materials and dishes) filled by glyphs
for longer.

**My recommendation:** A — one palette across nearly every skill's
materials, a matching UI kit, and the deepest discount, ending soonest.

**Or describe your own** (or name packs from the library).

## Scope

**In:**
- Ask (before the sale ends if possible); record in `docs/design/ui.md`
  (the art family, the icon sizes used); update `docs/design/README.md`.
- If a pack is bought: nothing else here; 0502 brings the icons into the
  private repository with `THIRD_PARTY_ASSETS.md` rows.

**Out (do not do):**
- Buying anything (Nick does); copying art into either repository (0502).

## Implementation steps

1. Ask with the prices and the deadline; record the answer.

Estimated size: about 50 changed lines.

## Acceptance criteria

- [x] `docs/design/ui.md` records the art family as decided.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- None.

## Completion notes

Decided: A, Clockwork Raven's Raven Fantasy Icons. Nick bought the collection
before its sale ended, and ticket 0502 put it in the game; the pack is in
`THIRD_PARTY_ASSETS.md` and the credits. Recorded in `docs/design/ui.md` and
`docs/design/open-questions.md` (Q1) with ticket 0523.

GDD: part 06 updated.

### For the next playtest

Nothing for the playtest: a decision.

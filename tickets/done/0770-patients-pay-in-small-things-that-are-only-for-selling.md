---
id: "0770"
title: "Patients pay in small things that are only for selling"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-31
---

# 0770 — Patients pay in small things that are only for selling

## Context

Three of Healing's eighteen patients paid in eggs, two in wool and the rest in
coins (ticket 0697), after they had brought small gifts before that. With the
smaller amounts of money there are now (ADR-0018), and bundles for what is worth
less than a copper, things to sell make sense again, and eggs from a patient
never did.

## Nick input

**Decision:** patients pay in the old things to sell, in bundles that fit
(2026-12-31).

## Scope

**In:**
- Carved button, wooden comb, pewter mug and silver thimble are items again,
  with their old pictures and values. How many go in a bundle follows from the
  value, by the rule all goods have: 25, 7 and 3 at quality 50, and a thimble
  sells by itself.
- All eighteen patients pay in one of them. No eggs, no wool, no coins.

**Out (do not do):**
- Taking `pays` out of the rules: old reports of a time away read it.

## Acceptance criteria

- [x] Each patient's card says what they give, and the bank gets it.
- [x] The four are among Only for Selling, have a source in the Almanac, and sell
      in bundles from the bank.
- [x] By the `worth` example every patient is within the band, none pays less
      than before, and an hour of a later one is worth no less than of an earlier.
- [x] An old save with eggs, wool or the four things keeps them all, and is paid
      nothing for them.
- [x] The GDD part this changes is updated (`private/docs/gdd/`).

## Tests required

- `crates/game/tests/cloth.rs`: the old save, and dearer things from later patients.
- `crates/game/tests/it/cloth.rs`: the card, the bank, the time away, the filter
  and the sale of each.
- `crates/game/tests/prices.rs`: the sizes of the bundles.

## Completion notes

- Seven patients give a little more than was first planned, so that no later
  patient is worse by the hour: sore hands, cut hand, cough, sore back, fever,
  burned arm and swollen knees.
- The Almanac's page of a thing that only patients bring says Sources, not Builds
  From, and a link to it leads to a patient who can be treated.
- What work pays in coins is still tested on the screens, with a patient changed
  for the test.
- The pictures were as large and bold as their neighbors, and are unchanged.
- The gallery's picture of the smithy's tools has no hoard any more: which of its
  things are Rare goes by their place in the list, and four more moved them.

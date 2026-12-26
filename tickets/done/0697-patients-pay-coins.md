---
id: "0697"
title: Patients pay coins instead of gifts that can only be sold
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0342"]
nick_input: none
completed: 2026-12-25
---

# 0697 — Patients pay coins instead of gifts that can only be sold

## Context

Healing's callers left a small gift. Four of the six kinds (carved button, wooden comb, pewter mug, silver thimble) were
used for nothing: the player sold them.

## Nick input

None. Decided on 2026-12-25: the patients who gave them pay coins.

## Scope

**In:** the thirteen patients who gave one of the four pay coins, about what the gifts sold for an hour at every
level; the card, the notice, the log and the away report say so; the four items go; old saves lose nothing.

**Out (do not do):** the eggs and the wool the other five give; the times, levels and cures of any patient.

## Acceptance criteria

- [x] A patient's card says what they pay, and the hour's coins.
- [x] The notice, the log and the report of a time away say what patients paid.
- [x] Healing's coins an hour are about what they were, at each patient's level, 8 and 20 above.
- [x] A save that holds the old gifts is paid for them, and no list still asks for one.
- [x] Live, away and split come to the same.
- [x] The GDD part this changes is updated.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/pay.rs`: the range, the hour, quality and prices, a second one, the content's checks, the
  report and its save, the old gifts, live = away = split.
- `crates/game/tests/it/cloth.rs`: `a_patient_who_pays_says_so_everywhere`, `what_patients_gave_before_is_paid_for`.

## Completion notes

- An action's new `pays` is the fewest and the most coins a success brings at quality 50 (`crates/rules/src/work/pay.rs`).
  Quality and the bonuses to prices change it as they change what goods sell for, so nothing counts that didn't
  count for the gifts. The part of a coin left over is paid by chance, so small sums lose nothing.
- Paid coins are `Event::Paid`, told apart from other money: "Earned from healing: 14c" in the notice and the log, a line
  and a row in the away report.
- Coins have no rarity: a paying patient has no lucky moment, and a rare dressing does nothing more for them.
  A rare thing used up only by them no longer says it can bring a rare one.
- The four items are in the list of things no more in the game (`gone`): a save that holds some is paid what they
  sold for, by quality and rarity, now with the bonus to prices as well. Keeping them sellable would have left four
  things in the bank and the collection that nobody can get any more.
- The skin's script (`docs/art/build_skin.py`, private files) was run: the pictures of the four and of ticket 0695's flat
  iron are gone. An icon with a picture and no row in `glyphs.ron` turns the whole picture skin off.
- The Collection's sheet cut a rare find's long name ("Folded steel goblin spear"): it takes a second line now. Four items
  fewer had moved the picture test on to such a name.
- Tests changed: `every_recipe_makes_more_than_it_takes` (`crates/game/tests/cloth.rs`) counts the pay as the worth of
  what is made; the full away report in `crates/rules/tests/report_saved.rs` has the new field.

Coins an hour in copper (40 hours, 8 seeds each), before and after, at the patient's level, 8 and 20 above (100 at most).
What falls short is the lucky gifts, which sold for more. The five who bring goods are as they were.

| Patient | Level | At it | +8 | +20 |
|---|---|---|---|---|
| Cut hand | 6 | 312 → 310 | 581 → 571 | 1,082 → 1,053 |
| Cough | 8 | 438 → 430 | 774 → 761 | 1,389 → 1,364 |
| Fever | 27 | 1,915 → 1,837 | 2,876 → 2,765 | 4,550 → 4,402 |
| Burnt arm | 32 | 2,800 → 2,719 | 4,156 → 4,050 | 6,510 → 6,404 |
| Swollen knees | 38 | 3,891 → 3,824 | 5,743 → 5,593 | 9,757 → 9,489 |
| Crushed fingers | 43 | 5,035 → 4,961 | 7,420 → 7,201 | 13,613 → 13,421 |
| Broken arm | 49 | 8,837 → 8,281 | 12,623 → 12,916 | 25,855 → 25,071 |
| Deep cut | 55 | 9,578 → 9,334 | 17,592 → 15,706 | 30,909 → 29,372 |
| Bad lungs | 61 | 20,782 → 19,270 | 33,756 → 32,607 | 59,707 → 58,302 |
| Arrow wound | 68 | 35,413 → 34,417 | 57,075 → 56,225 | 96,575 → 94,673 |
| Crushed foot | 74 | 42,106 → 41,310 | 69,014 → 65,835 | 102,557 → 100,978 |
| Old wound | 81 | 127,258 → 121,851 | 189,902 → 184,772 | 258,275 → 253,057 |
| Boar wound | 90 | 121,772 → 116,929 | 169,159 → 162,064 | 181,418 → 173,849 |

GDD: part 01, "Cloth, leather and alchemy".

### For the next playtest

- Alchemy, Healing: treat Cough. The card says what it pays, a notice says what was paid.
- Leave it running, close the game and come back: the report says what patients paid.

---
id: "0733"
title: "A recipe sells what it makes below a quality"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: done
---

# 0733 — A recipe sells what it makes below a quality

## Context

Training a craft fills the bank with poor goods that are sold by hand. `docs/design/economy.md`, *Auto-Sell*.

## Nick input

Decided: "Sell Below" a quality and "Keep Rare" for each recipe, off and on at first. Only what the work makes from now
on. Goods worth less than 1c are saved up and sold a bundle at a time, and those worth less than 10c ten at once.

## Scope

**In:** the rules, the save, the forecasts, time away and its report, the log; Auto-Sell on a recipe's sheet.

**Out:** gathering, selling what the bank has already, the bank's page.

## Acceptance criteria

- [x] What is below the mark is sold as it is made, rare goods by choice, and nothing older ever is: `rules/tests/autosell.rs`.
- [x] Cheap goods are saved up, sold at the bank's bundle size and pay, and can be taken back: the same tests.
- [x] Live, away, and saved and opened again in the middle come to the same: `hours_away_are_hours_at_the_screen_and_the_report_counts_the_sales`.
- [x] A full bank stops no work whose goods are all sold, and "Runs out in" says so.
- [x] The log has one line for the sales, and no notice comes: `goods_sold_as_they_are_made_are_one_line_of_the_log_and_no_toast`.
- [x] Goods worth 1c up to 10c are saved up and sold ten at once: `goods_worth_a_few_copper_wait_and_are_sold_ten_at_once`.
- [x] A recipe's sheet has Auto-Sell, with Sell Below, Keep Rare and what is saved up, all by mouse: `tests/it/auto_sell.rs`.
- [x] A scenario in `play.ron`, and the times of `speed.rs` with it on.

## Test plan

The rules' tests above; `it` clicks for the sheet; pictures of the sheet with the most materials and of the forge.

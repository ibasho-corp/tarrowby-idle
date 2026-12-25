---
id: "0626"
title: The homestead page under its yard
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0626 — The homestead page under its yard

## Context

The yard (0625) takes 160 pixels the page's list and sheet had. A boat's
twelve materials stood in one row of twelve columns, too narrow for their
names, and a fire offered the seven hottest fuels: the others could not be
burned while hotter ones were held, and nothing said so.

## Nick input

None.

## Scope

**In:** the picked station in three parts under the yard; the materials in rows and
columns; the fuels that had no line; texts short enough for their places.

**Out:** the need's own widget and its way to a source (the links ticket).

## Acceptance criteria

- [x] A station with a fire or loads has it beside its next grade; a project alone has the width.
- [x] Every material of every project has a line of its own with its name.
- [x] Every fuel held can be picked; the last line says how many more there are.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `skin::glyph::homestead`: `every_material_of_every_project_has_room_for_its_name`.
- `tests/it/homestead.rs`: `every_fuel_held_can_be_picked`.

## Completion notes

`paint_needs` puts any number of things in as few columns as leave each its
height. `FireView::more` turns to the fuels that have no line.

---
id: "0407"
title: Combat page, Arms and Tools sheets, Character, Settings (minimal)
type: feature
milestone: M1 Vertical slice
model: sonnet-5 / gpt-6.1-terra
effort: high
status: todo
blocked_by: ["0208", "0403"]
nick_input: none
completed:
---

# 0407 — Combat page, Arms and Tools sheets, Character, Settings (minimal)

## Context

The slice's remaining pages: one combat area with our own fight panel,
read-only skill sheets for Arms and Tools (their skills gain from use),
the Character page (characteristics and the skill tree), and a minimal
Settings page with save export/import
([`docs/architecture.md`](../../docs/architecture.md) §10.5, §12
(storage), §13.6, §13.9; [`docs/design/combat.md`](../../docs/design/combat.md),
[`docs/design/skills.md`](../../docs/design/skills.md)).

**Mouse only** (Nick, 2026-12-20, ticket 0010;
[ADR-0011](../../docs/adr/0011-mouse-only-no-keyboard-shortcuts.md)):
no keyboard shortcut, focus, key path or help row naming keys; every
control is a click, and Harness tests click. Where this ticket's text
below still says keys, ADR-0011 wins; ticket 0408 removes whatever a
merged ticket added for the keyboard.

## Nick input

None.

## Scope

**In** (build plan T16): `pages/combat.rs` (area picker, our own fight
panel: wounds, foe, swing bars, loot line), `pages/sheet.rs` (passive
skill sheets for Arms and Tools), `pages/character.rs` (characteristics,
skill tree), `pages/settings.rs` (export/import save, toast kinds, the web
storage note), painters; Harness tests.

**Out (do not do):**
- Equipment, modes, auto-heal settings (T24); Knacks tab (T41); full
  Settings (T49).

Files touched: `crates/game/src/{pages/{combat,sheet,character,settings}.rs,skin/glyph/{combat,sheet,character,settings}.rs}`.

## Implementation steps

1. `pages/combat.rs`: `CombatView`: area picker (areas from content,
   locked reasons), our fight panel (our wounds bar, the foe with prefix
   and wounds, swing timers as bars, the last loot line), Engage/Flee
   intents (`FightCmd`).
2. `pages/sheet.rs`: `SheetView` for `Sheet` layout pages (Arms, Tools):
   each skill with whole number, decimals and a fractional bar, grouped
   by tab.
3. `pages/character.rs`: characteristics (Brawn/Wits/Spirit groups),
   the skill tree (parents and children across pages).
4. `pages/settings.rs`: export the save text, import a save text through
   player files, toast kinds on/off, the first web session's note that
   browsers may clear site data.
5. Painters (`CREATURE`, `BUTTON` hits); routing lines in
   `shell/intent.rs`; text keys in `en.ron`.

Estimated size: about 1,700 changed lines.

## Acceptance criteria

- [ ] Engaging the woodland area from the page starts a fight whose panel follows the rules' state; Flee stops it.
- [ ] Arms and Tools show every hosted skill with its value; Character shows the characteristics and the tree.
- [ ] Export then import of a save restores the same world hash.
- [ ] Every control is a recorded hit; Settings offers no keys row and does not open the engine's Options or Key bindings screens (ADR-0011).
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- Unit: each page's `build` on a fixture world (in a fight, after a death, fresh).
- View snapshots: one per page.
- Harness: click an area engages; export/import round trip.

## Completion notes

*(Filled in by the session that completes the ticket.)*

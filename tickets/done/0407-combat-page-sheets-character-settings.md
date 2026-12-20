---
id: "0407"
title: Combat page, Arms and Tools sheets, Character, Settings (minimal)
type: feature
milestone: M1 Vertical slice
model: sonnet-5 / gpt-6.1-terra
effort: high
status: done
blocked_by: ["0208", "0403"]
nick_input: none
completed: 2026-12-19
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

- [x] Engaging the woodland area from the page starts a fight whose panel follows the rules' state; Flee stops it.
- [x] Arms and Tools show every hosted skill with its value; Character shows the characteristics and the tree.
- [x] Export then import of a save restores the same world hash.
- [x] Every control is a recorded hit; Settings offers no keys row and does not open the engine's Options or Key bindings screens (ADR-0011).
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- Unit: each page's `build` on a fixture world (in a fight, after a death, fresh).
- View snapshots: one per page.
- Harness: click an area engages; export/import round trip.

## Completion notes

**What was done.**

- `pages/mod.rs`: what several bodies share: `BarView` (a clock's steps
  done of its length and the time left), `SkillRow` (a skill's name,
  icon, `Level`, whole points and dimmed six decimals, its depth in the
  tree and its page), with `skill_row` and `content_tabs` (the tabs as
  the skill pages' `TabView`).
- `pages/combat.rs`: `CombatView`: the areas in content order, each with
  its creatures and their share of the spawns, why a locked area is
  locked, the one fought in and the creature fought for marked; the
  character's wounds (with the flee line), weapon and QL (or why there
  is none) and swing; the fight (area, the foe with its prefix, wounds
  and swing, or the wait for the next foe; resting); the time left while
  dead; why a fight can't start (`engageable`'s refusal); Flee; the last
  kill's loot line; the kills. `input` reads the pointer alone: a click
  on an area row engages any of its creatures, on a creature row that
  one (`FightCmd::Engage`; the `CREATURE` item packs row and slot,
  `target`/`untarget`), Flee sends `FightCmd::Flee`. The world keeps no
  loot, so `note` keeps a `LootLine` in `UiState` from the frame's and
  the commands' events (a kill opens it, the drops that come with it
  join it; what is bought or gathered later doesn't).
- `pages/sheet.rs`: `SheetView` for `Sheet` pages (Arms, Tools): one
  group per tab with its skills, then the hosted skills no tab names.
  Read-only: nothing to click.
- `pages/character.rs`: `CharacterView`: the content's tabs (`TAB` hits,
  `Intent::Tab`), the characteristics by set (sets by id, as the
  sidebar's foot; each with its mean; three decimals) and the whole
  skill tree (roots in id order, each followed by its children, with
  depth). The Knacks tab says it is empty (T41).
- `pages/settings.rs`: `SettingsView`: Export (the save through
  `saves::offer`), Import where `ctx.platform.can_pick_files()`
  (`saves::ask`), a line where a dropped file is heard, the browser's
  note where the save is in site storage (`StoragePlace::Browser`), what
  the page said last, and a switch per `ToastKind` (all eight), which turns
  the kind off in the shell's `Toasts` (the log keeps it). Every control is a `BUTTON` hit; no keys row,
  no way into the engine's Options or Key bindings.
- Routing (`shell/intent.rs`): `page_view` builds the four bodies,
  `page_pointer` sends the pointer to their `input`; new intents
  `Export`, `Import`, `ToggleToast(kind)`, run by the shell
  (`shell/mod.rs`), which also feeds events to `combat::note`.
  `PageView::Combat` holds a `Box<CombatView>` (clippy's
  `large_enum_variant`). The system hook imports a dropped `.ron` save as
  it does a picked one (a desktop has no picker).
- Painters `skin/glyph/{combat,sheet,character,settings}.rs`, called
  from the shell painter inside the page's frame;
  `cell_bar` in `skin/glyph/mod.rs`. Bars are pixel overlays (wounds in
  the danger ink with an ochre flee mark, swings, the death timer), a
  skill's fraction a one-pixel bar along its row. Sheets and the tree
  flow into columns; a sheet's group that doesn't fit starts the next
  column.
- Text keys `combat.*`, `locked.*`, `refused.*` (the combat refusals),
  `character.empty`, `settings.*` in `en.ron`.
- Tests (`tests/it/sheets.rs`): each page's `build` on a fixture world
  (the rules' tiny content plus a combat page, a sheet and a character
  page): fresh, in a fight (the panel matches the rules' fight), after a
  death; the loot line from events; the sheet's groups and the untabbed
  host; the sets and the tree; settings on a desktop and on the web.
  Goldens `tests/views/{combat_fresh,combat_fighting,combat_dead,
  sheet_arms,character_sets,character_tree,settings_desktop}.ron`.
  Harness, by clicks only on the game's content: clicking the woodland's
  first creature engages it, the panel follows the fight, Flee stops it,
  clicking the area engages any; Arms and Tools show every hosted skill
  and Character every characteristic, its Skill tree tab every skill;
  Export, more play, then the exported file picked restores the same
  world hash; every settings control is a hit that stays in the shell
  and the page has no other button. Unit tests of `target`, shares,
  three decimals and the sheet's columns.

**Deviations.**

- Mouse only (ADR-0011, ticket 0010): no `page_action` or focus regions
  for these pages, no key path; the acceptance line about key paths was
  replaced by "every control is a recorded hit".
- The toast switches last for the session (an imported save starts them
  all on again): keeping settings across runs is T49's.
- The words of the rules' own stops (`stopped.fled`, `stopped.no_weapon`,
  `stopped.requirement_lost`) are added here: ticket 0405's toast showed
  their keys.
- No `play.ron` scenario: a scenario can't click (engine 3472, noted in
  `engine-notes.md`), and adding key steps would go against ADR-0011.
  The pages are driven by clicks in the Harness tests instead; 0601
  closes the slice's scenarios.
- The round-trip test suspends the game before the picked file arrives
  (as a browser's picker does): `Harness::system` plays a frame, which
  would tick the imported world once.
- The tree has no scroll: it flows into columns (139 skills fit in four
  at 160 × 45); a longer list is cut. A scroll bar for the pointer comes
  with the shell's scroll work (0408 / T43).
- No GDD change: the private repository has no `docs/gdd/` at the pin,
  and these pages add no game system (combat's rules are 0208's).
- `docs/architecture.md` §13.6: `Combat(Box<CombatView>)` and the three
  new intents.

**Engine gaps.** `play.ron` has no pointer step (engine 3472): noted in
`engine-notes.md`. No other engine change needed.

**Size.** About 1,790 production lines of Rust (estimate for the whole
ticket 1,700 changed lines; production estimated at about 900), 535 of
tests, 426 of generated goldens. Ratio about 2: the view structs and
their docs are most of it; no engine friction found.

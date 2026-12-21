---
id: "0010"
title: The game is mouse-driven, with no keyboard shortcuts
type: design-decision
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: decision
completed: 2026-12-20
---

# 0010 — The game is mouse-driven, with no keyboard shortcuts

## Context

The architecture and the UI proposal said "mouse first, every click has
a key path": a long-form `ActionSet` with shortcuts (`NextRegion`,
`Toggle`, `GoBank`…), keyboard focus regions, a help row at the bottom
naming the player's keys, and Harness tests walking every hit by keys
([`docs/architecture.md`](../../docs/architecture.md) decision 16,
§13.5–§13.7, §14;
[ADR-0009](../../docs/adr/0009-a-960x540-console-mouse-first-with-key-paths.md)
decision 2; [`docs/design/ui.md`](../../docs/design/ui.md) §5). The M1
screen tickets (0401, 0403–0407) and the slice closure (0601) were
written on that. Visions of Shuyi, the studio's other game, is played
from the keyboard, and this game had copied its habits.

Nick raised it himself, unasked, on 2026-12-20.

## Nick input

**Decision**, given by Nick before it was asked.

### How is the game played: mouse, keys or both?

**A. Mouse only — like Melvor Idle or Cookie Clicker**
How it works there: every action is a click on something on screen; the
keyboard types a search or a name and does nothing else.
How it would feel here: everything the player can do is visible on
screen; nothing to learn, nothing hidden behind a key.

**B. Mouse first, with a key path for everything — like Factorio's or
Stardew Valley's menus** *(the old default: architecture decision 16)*
How it works there: the mouse plays, and every click also has a key or
a pad path, with a help row naming the keys.
How it would feel here: keyboard players can drive the whole shell, at
the cost of a help row, focus highlights, shortcuts to learn and to
test.

**C. Keyboard first — like Visions of Shuyi**
How it works there: the keys drive every screen; the pointer helps.
How it would feel here: fast for players who learn the keys, but an
idle game with hundreds of cards and slots is slower to walk by keys
than to click.

**Nick's choice: A.** His words (2026-12-20):

> "the game should be mouse driven probably no keyboard shortcuts tbh just wanna make that clear since visions of shuyi is opposite approach"

## Scope

**In:**
- Record the decision: this ticket, `docs/design/ui.md` §5 (decided),
  ADR-0011 (superseding the key-path part of ADR-0009), the
  architecture's decision 16, §13.5–§13.7 and §14, the build plan's rows,
  the roadmap.
- The downstream tickets that are still `todo` and not edited by an open
  pull request: 0404, 0405, 0406, 0407 and 0601 drop their key-path criteria
  (ask-nick, *Recording the answer* step 4); 0403's criteria likewise.
- A follow-up ticket, 0408, that takes out whatever the merged screen
  tickets added for the keyboard.
- The engine needs of a mouse-only game that no engine ticket covers,
  listed as proposed in the roadmap.

**Out (do not do):**
- Any code; filing engine tickets (each needs Nick's OK, `engine-change`).
- The GDD (`private/docs/gdd/`): controls are not a game system; the
  draft (private pull request 1) still says "a keyboard path for
  everything" in its screen and controls lines and is corrected when it
  is next rewritten.

## Implementation steps

1. Write this ticket, ADR-0011 and the design file's section.
2. Mark the old text superseded in the architecture and the build plan.
3. File 0408; edit the downstream tickets' criteria.
4. Read engine tickets 2429, 2430, 4133, 3230 (engine pull request 1074),
   the engine's open tickets and its own screens at this game's pin, and
   list what a mouse-only game needs that none covers.

Estimated size: about 450 changed lines (documents only).

## Acceptance criteria

- [x] `docs/design/ui.md` §5 says mouse only, decided by Nick 2026-12-20, with his words.
- [x] ADR-0011 is written and indexed; ADR-0009 is marked partly superseded by it.
- [x] The architecture and the build plan no longer ask for key paths, a help row naming keys, or key-path tests.
- [x] Ticket 0408 is filed, blocked by the slice's screen tickets.
- [x] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system (this one changes none: controls only; see *Out*).
- [x] All gates in the `run-gates` skill that apply to documents pass.

## Tests required

- None (documents). Gates: `cargo fmt --all --check`, `typos`.

## Completion notes

**The rule set** (recorded in [`docs/design/ui.md`](../../docs/design/ui.md)
§5 and [ADR-0011](../../docs/adr/0011-mouse-only-no-keyboard-shortcuts.md)):

- Every control is something to click on screen: sidebar rows, cards,
  buttons, tabs, slots, a **Menu button in the header** in place of
  Cancel/Esc (autosave, then the pause menu: Resume, back to the title),
  and the mouse wheel and a scroll bar to scroll. Right-click opens an
  item's menu; shift-click acts on many.
- No keyboard shortcut for any game action, no help row naming keys, no
  keyboard focus paths, no "keys reach every row" tests.
- Typing text into a search or name box stays.
- AGENTS.md's "never hard-code a key" still holds, trivially: the game
  names and binds no key of its own.

**What changed:** ADR-0011; ADR-0009 status and index; `docs/design/ui.md`
(§1 bottom row, §4, §5, Settings row, status line);
`docs/design/README.md`; `docs/architecture.md` (decision 16, §13.5,
§13.6, §13.7, §14, §15); `docs/plan/build-plan.md` (0401, 0403–0407, 0601,
T43 rows); `docs/ROADMAP.md`; tickets 0403, 0404, 0405, 0406, 0407 (a
mouse-only note and their key-path criteria), 0601 (blocked by 0408; no
key in its scenarios) and 0110 (its input half is answered).

**Not edited, on purpose:** ticket 0401 (its pull request is open and
moves it to `done/`); the parts of 0403 its two open pull requests edit.
Ticket 0408 removes what they add.

**Follow-up tickets:** 0408 (remove keyboard shortcuts and key paths from
the slice's screens).

**Engine needs no engine ticket covers** (listed as proposed in
[`docs/ROADMAP.md`](../../docs/ROADMAP.md), *Requests to Shuyi Engine*;
not filed): the engine's Options and Key bindings screens can be left
only by Cancel, and their yes/no questions and the volume box answer to
keys only; the ship bar's `settings` part requires a Key bindings screen
and can't be waived (4051 refuses it); 2429 checks that a no-controller
game's target has a keyboard, where a mouse-only game needs a pointer;
no engine scroll bar to click or drag. Engine tickets that already cover
the rest: 2430 (the cursor stays shown, a hand over hits), 4133 (pop-up
menu, closed by a click outside), 2431 (pointer repeat, double click),
3472 (the script clicks, for `play.ron`), 2429 (no pad table, optional
actions).

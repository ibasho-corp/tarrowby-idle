# ADR-0011: Mouse only: no keyboard shortcuts

- **Status:** Accepted; the clause of decision 1 on the engine's `PauseMenu` superseded by ADR-0012
- **Date:** 2026-12-20
- **Related tickets:** 0010, 0408, 0401, 0403, 0404, 0405, 0406, 0407, 0601
- **Supersedes:** decision 2 of ADR-0009 (the key paths), and nothing else of it

## Context

Nick decided on 2026-12-20 that the game is played with the mouse alone
(ticket 0010, [`docs/design/ui.md`](../design/ui.md) §5): no keyboard
shortcuts for game actions, no help row naming keys, no keyboard focus
paths. Typing into a search or name box stays.

ADR-0009 decision 2 had said every clickable thing has a focus path, the
game's `ActionSet` is long-form (`NextRegion`, `Toggle`, `GoBank`…) and
the six UI actions are required. That came from the engine's input rules:
the engine is actions-first, its screens declare the actions they react
to, and its pointer is "never required" (engine ADR-0134 §7): every
widget that takes the pointer also takes its keys.

The engine's own screens a game shows (the pause menu, Options, Key
bindings) react to the six `UiAction`s (Up, Down, Left, Right, Confirm,
Cancel), and a keymap must bind each of them; Esc always cancels. Engine
ticket 2429 (in engine pull request 1074, not merged) lets a game state
that it takes no controller and mark its own actions `optional`. The
six `UiAction`s stay required under it.

## Decision

1. **The pointer drives the game.** Every painter records a hit for
   everything a player can do (`buf.hit`, the `WidgetKey`s of
   architecture §13.6), and each page's `input` reads only
   `input.pointer()`: `clicked`, `over`, `held` (shift-click), the
   right button, and `wheel`. There are clickable controls for
   everything a key once did: sidebar rows, tabs, cards, buttons, slots,
   a close mark on each modal, a scroll bar beside each list or grid
   (arrows and a track to click, drawn with the game's own hits) and the
   wheel, and a **Menu button in the header** where Cancel was: it
   autosaves, then pushes the engine's `PauseMenu` (Resume, back to the
   title). Settings is the sidebar's fixed row; Quit is on the title,
   where `ctx.platform.can_quit()`.
2. **The game's `ActionSet` keeps only what the engine requires**: the
   six `UiAction`s (`Action::Ui(UiAction)`), with the keymap's default
   keys, so the engine's own screens and widgets keep working. The game
   adds no action of its own (no `NextRegion`, `Toggle`, `ItemMenu`,
   `Bulk`, `Search`, `Go*`), binds nothing to a mouse button (the
   right-click is read from the pointer, not from a `MouseRight`
   binding), and its `Shell` declares no action (`actions()` gives an
   empty list).
3. **No key is named anywhere** the game writes: no help row (the
   shell's bottom row names no key), no `{Action}` span in the game's
   text, no tip saying "press". The engine's own help lines are text
   keys in the game's `en.ron` (`pause.help`, `over.help`,
   `options.help.*`, `title.help`): the game words them without keys, or
   leaves them empty.
4. **No keyboard focus.** No `Focus` regions, no `FocusView`, no key
   navigation, no 2D grid cursor. Hover highlights what is under the
   pointer; a modal takes the pointer first and a click outside closes
   it.
5. **What the engine's widgets do with the six `UiAction`s is the
   engine's** and stays: the title's `Menu` still moves on Up and Down,
   a `NameBox` still takes Enter. The game adds nothing on top and tests
   none of it.
6. **Tests click.** Harness tests drive the shell with
   `Harness::click`, `click_text`, `point` and `wheel`; no test walks
   the screen by keys. `play.ron` keeps `act(...)` steps only where an
   engine screen or widget answers them (the title's menu, the pause
   menu); a scenario that must click in the shell waits for engine 3472
   (script pointer steps), or uses a tools-only debug channel meanwhile.
7. **When engine 2429 lands**, the game states it takes no controller
   (its `CONTROLLER` constant) and drops its pad table; nothing else
   changes, since the game has no action of its own to mark `optional`.
   The six `UiAction`s keep their default keys until the engine lets a
   game whose engine screens are all played by pointer go without them
   (a proposed request, [`docs/ROADMAP.md`](../ROADMAP.md)).

AGENTS.md's "never hard-code a key" still holds, trivially: the game
names and binds no key.

## Consequences

- Less to build and test: no focus code, no shortcut actions, no help
  row, no key walk (architecture §13.5's help row, §13.7's key column,
  §14's key-path test and build plan T43's bank keyboard are gone).
- Every control must be visible and big enough to click: the 960×540
  console's cells are 6×12 pixels, so a clickable target is at least a
  whole cell row and the painters say so in their hits.
- The engine's own screens are not yet fully pointer-played: Options and
  Key bindings are left only by Cancel (Esc), and their yes/no questions
  and the volume box answer to keys. Until the engine changes (proposed,
  not filed), the game opens neither from the shell or the title: its own
  Settings page holds the rows it needs (save export and import, toast
  kinds, and volume, fullscreen and language when they are wanted, read
  and written through `ctx`'s settings). A ticket that finds it cannot do
  without the engine's Options screen shows it and records the Esc-only
  exit in `engine-notes.md`.
- The ship bar's `settings` part (`verify --complete`) asks for a Key
  bindings screen; the game will either show the engine's (with the
  limits above) or need the engine to let a game with no bindings of its
  own skip it. `verify --complete` is out of CI already (engine 4051).
- Typing into the bank's search box sends key presses; the keymap's
  default letter keys for the `UiAction`s must not fire while it has the
  text (ticket 0408 checks it, and writes an `engine-notes.md` entry if
  they do).
- A player who prefers keys has none; a future accessibility need
  (a screen reader, switch access) is a new decision for Nick.

## Alternatives considered

- **Mouse first, with a key path for everything** (ADR-0009 decision 2)
  — Nick chose otherwise; it also cost a focus system, a help row and a
  key walk on every screen.
- **Keyboard first, as Visions of Shuyi** — Nick named it as the
  opposite of what he wants; slow on a screen of hundreds of cards and
  slots.
- **Remove the six `UiAction`s now** — the engine's pause menu, Options
  and Key bindings need them, and a keymap without them doesn't load.

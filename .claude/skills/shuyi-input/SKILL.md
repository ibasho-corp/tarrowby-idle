---
name: shuyi-input
description: Use when reading input in a screen, adding or changing an action, editing `files/keymap.ron`, writing text that names a key or button, or when `lint` reports `SH2101`. Covers actions never keys, the keymap, help text, controllers, targets without a keyboard. Not for building a screen (shuyi-screen) or the other checks before a push (shuyi-gates).
license: MIT OR Apache-2.0
metadata:
  version: "1.0"
---

# Input: actions, never keys

Players rebind every key and button, and different layouts already use
different keys. So a key written into a game's code, or into text a
player reads, is a bug: it stops working, or lies, after a rebind. A
screen reacts to the game's **actions** (Up, Confirm, Jump), the keymap
file says which keys and buttons give them, and text names a key through
the player's keymap.

## When to use it

- A screen reads input, or a new kind of input is needed (a jump, a
  menu key).
- `files/keymap.ron` changes: default keys, controller buttons, a
  target's buttons, repeat timings.
- Text names a key or a button ("{Confirm} play").
- `cargo shuyi lint` or `check-keys` reports `SH2101`, or `check
  --target` says a screen's controls don't fit.

## When not to

- Building the screen around the input: `shuyi-screen`.
- Running every check before a commit: `shuyi-gates`.

## Steps

1. **React to an action.** A screen's `update` gets a `FrameInput` of
   the game's actions: `input.actions` holds those pressed this frame
   (a held repeatable action comes again at the keymap's repeat rate),
   and `input.is_held(action)` says whether one is held down.

   ```rust
   for &action in &input.actions {
       match action {
           UiAction::Right => self.step(Dir::Right),
           UiAction::Cancel => return Transition::Pop,
           _ => {}
       }
   }
   ```

2. **Declare the actions the screen reacts to** in `Screen::actions`,
   every one it reads: `Some(vec![UiAction::Confirm, UiAction::Cancel])`.
   `cargo shuyi check --target all` checks that the required ones bind to
   distinct inputs of each target. In tests, the Harness hands a screen
   only the actions it declares. `None` counts as every action, and
   `check --target` warns about it.

3. **Bind the defaults in `files/keymap.ron`.** Each action, by its
   name, gets up to three key chords in each layout, and buttons in
   `pad`. Name each button by its place on the pad (`South`, `East`,
   `DpadUp`, `LeftStickUp`), never its label ("A"):

   ```ron
   layouts: [(id: "Arrows", name: "layout.arrows", keys: {
       "Right": ["Right", "d"],
       "Confirm": ["Enter", "Space", "z"],
       "Cancel": ["Backspace", "x"],
   })],
   pad: { "Right": ["DpadRight", "LeftStickRight"], "Confirm": ["South"], "Cancel": ["East"] },
   repeat: (delay_ms: 300, interval_ms: 70),
   ```

   Two buttons pressed together are a chord (`"RightTrigger+West"`). A
   button listed in `layer_buttons: ["RightTrigger"]` is a layer button:
   held first as long as you like, it gives its chords' other buttons a
   second meaning, and tapped alone it gives its own action on release.
   A guide while it is held reads `InputState::held_layer` and
   `Keymap::chords_with`.

   Plain `Escape` and `Delete` may not appear: the rebinding screen keeps
   them (Escape backs out of a capture, Delete empties a slot). `cargo
   shuyi check` reads the file, and names a wrong one by its line.

4. **Name keys in text through the keymap.** In `files/en.ron`, an
   action's name in braces shows the player's own key for it, and
   `{Cursor}` the four direction keys:

   ```ron
   "title.help": "{Confirm} play · {Cancel} leave",
   ```

   A screen reads it with `ctx.text_styled("title.help", &[])`, which
   puts each key's name in a key span, and its skin prints it with
   `buf.print_styled(x, y, &help, ctx.palette.text_colors_on(fg, bg))`:
   the keys stand out once the palette has `key` (and `key_bg` for the
   cells behind them). Text built in code names a key with
   `key_name(ctx.help_keys(), action)` (`shuyi::ui::input::help_keys`),
   and a help bar of such keys is `help_line_styled`. All follow the
   device the player pressed last: keys on the keyboard, the pad's own
   button names on a controller. To draw each key as a key cap (boxed,
   bold, one letter as its capital), the game's `GameData::key_caps`
   returns a `KeyCapStyle` (`shuyi::ui::frame::key_cap`); the box is
   `key_bg` with a `key_edge`. A cap takes a cell more than its name:
   measure a hint with the frame's widths, `help.width(buf.widths())`.
   `KeyCapStyle::with_arrows(image, part)` draws `{Cursor}` on the arrow
   keys as that picture of the arrow cluster.

5. **Check it:** `cargo shuyi lint` (or `cargo shuyi check-keys`) fails
   on a key named in code or text, with its file and line, and `cargo
   shuyi check --target all` on controls that don't fit a target.

## The rules

1. **React to actions, not keys.** A new kind of input is a new action
   of the game's own, never a key read in a screen.
2. **Name keys only through the keymap**: `{Action}` placeholders, or
   `key_name` and `HelpKeys`. Never write "F", "[Space]", "Esc",
   "arrows" or "WASD" into player text. Hint text keeps its keys in key
   spans (`ctx.text_styled`, `help_line_styled`), so the palette's `key`
   colours paint them; `text_with` and `help_line` give the same words
   with no roles.
3. **Expect any key, or none.** An optional action may have no key: the
   text shows the language's "not mapped" words (`keys.not_mapped`). Two
   actions may share a key in one layout.
4. **The defaults are the game's**, in its keymap file. The player
   changes them; the game's code never picks a key.
5. **A key no player can rebind** (Escape cancels, in the short path's
   actions) is the action set's `fixed_keys`, data like the rest, never a
   match on a key in a screen.
6. **Held and repeated input comes from the engine's input state**, with
   the timings in the keymap file (`repeat`). A screen never times key
   presses itself.
7. **Controllers are keys too.** Every rule holds for buttons. Data names
   buttons by their place; the engine swaps Confirm and Cancel on a
   Nintendo-style pad, and turns a stick pushed far enough (`stick`'s
   thresholds) into one held direction button.
8. **Presses reach fixed steps once.** A tick stage reads input from
   `TickInput`, never from `FrameInput::actions`: `TickDriver` keeps a
   frame's presses and releases until a step runs, gives each to exactly
   one step, and never gives a key repeat to a step.
9. **Pointing is never the only way.** A screen hands its menu the
   frame's pointer beside its actions (`Menu::point_with_sound`; a
   question `Ask::point`, the letter grid `NameEntry::point`, a list of
   its own the wheel through `ListCursor::scroll_by`), and a game's own
   painter records the same hit areas as the engine's (`grid_item(row,
   col)` for a cell of a table), and a
   grid screen turns a click on a tile (`GridSkin::tile_at`) into what
   Confirm does there. Nothing binds the pointer, and it never enters a
   command: the command sent is the one a key would send. A screen never
   times a press itself: `PointerInput::repeats` counts the held press's
   repeats this frame (the keymap's repeat, while it stays on the hit
   area it began on), `double_clicked` is the hit area of a double
   click, on its second press (the target's `input.double_click_ms` and
   `input.double_click_px`), and
   `wheel_x` is the wheel sideways, positive to the right.
   The cursor
   stays shown on a screen that records a hit area and is a hand over
   one a click chooses, with no code; a screen asks for another shape
   for a frame with `ctx.set_cursor(CursorShape::Text)` in its update.
10. **The other mouse buttons and the modifiers are keys.** A keymap
    binds `MouseRight`, `MouseMiddle`, `MouseBack`, `MouseForward`,
    `Shift`, `Ctrl` and `Alt` like any key, never shifted
    (`Shift+MouseRight` is refused). A shift-click is a click whose
    `PointerInput::held` has the game's own Shift-like action, never
    a check of the Shift key. `MouseBack` and `MouseForward` go down
    only on the web and on Windows: an action bound to one has another
    key too.

## The short path's actions, and leaving them

A game made with `shuyi new` plays with `UiAction`'s six moves: `Up`,
`Down`, `Left`, `Right`, `Confirm` and `Cancel`, every one required and
rebindable, the four moves repeating while held. Its `stages::Action`
names them; a game made with several perspectives whose flow has a door
plays with `stages/door.rs`' `Action` instead, the six moves and
`Travel`, which `files/keymap.ron` binds like the others. The engine's own
screens and widgets (menus, the options and key bindings screens) react
to them too.

A game that needs more (a jump, an undo, a map's own keys) writes its
actions with `shuyi::action_set!` (in the prelude): the six, then its own,
each with its doc, `: repeat` on one that repeats while held, and
`: optional` on one the player may leave with no key (a shortcut the
game also offers on screen); `: optional repeat` is both:

```text
shuyi::action_set! {
    /// Everything a player can ask for.
    pub enum Action: UiAction + {
        /// Take back the last move.
        Undo: repeat,
        /// Show or hide the grid.
        ToggleGrid: optional,
    }
}
```

It writes the enum and its `ActionSet`: the six as `UiAction` has them
(the menus' moves, the four directions repeating, plain `Escape`
cancelling, all in the engine, so the game's code names no key), its own
with no `ui`, every action rebindable, and required unless its line says
`optional`, named in the keymap
file by its variant (`Undo`), and labelled on the Key bindings screen by
the text key `key_bindings.action.<name in snake case>`
(`key_bindings.action.undo`, `NextUnit` → `next_unit`), which the
language file gives words. A game that saves its actions writes
`#[derive(Serialize, Deserialize)]` above the enum. Anything else after
an action (`repeat optional` too) is a compile error naming it. The
keymap file still lists an optional action, with `[]` where it has no
key.

A set the macro doesn't write (actions that share a key, one the player
can't rebind, a jump the menus take for Confirm) implements `ActionSet` by hand, the long form:

- `ALL`, every action in order, and `name`, each one's name in the
  keymap file and the saved bindings;
- `is_repeatable`, `is_required` (the player must keep a key and a
  button on it), `is_rebindable`;
- `group`: which actions may share a key (`()` when none may);
- `ui`: the `UiAction` an engine widget takes it for, if any, so menus
  keep working;
- `fixed_keys`: the keys every keymap has on top of the player's. A
  game's code names no key, so a fixed key lives in a file its
  `shuyi.ron`'s `check_keys` lists in `key_files`;
- `label_key`, optional: the text key of each action's label on the Key
  bindings screen.

Then the game's data is `BasicData<MyAction, stages::Own>`, its
`BasicGame<MyAction, stages::Own>` (with `stages::Action` naming
`MyAction`, so the stages use it too), and `files/keymap.ron` names every
action of `ALL`. A game with a door between two stages keeps `Travel`:
`stages::door` hands the flow `Action::Travel`, so `MyAction` grows the
door's `Action` (`stages/door.rs`) or has a `Travel` of its own, and the
keymap keeps its keys. An engine screen declares the game's actions for the
`UiAction`s it reacts to with `ui_actions` (`shuyi::ui::input`).

## The player's keys

The player rebinds on the engine's Key bindings screen
(`shuyi::ui::screens::key_bindings`). `KeyBindingsScreen::all(ctx)` lists
every action with a `label_key` (each one `action_set!` writes): those
that must keep a key under their heading, then the others. A set written
by hand gives its rows instead, `KeyBindingsScreen::new(ctx, &ROWS)`, each
`(action, text key, RowGroup)`, a `RowGroup::Shared` for a key group of
its own. The screen has three key slots per action in each layout, three
button slots, saved for the player. It refuses to close while a required action has no key or
no button. A keymap file with several `layouts` lets the player pick one
on the layout picker; `layout_picker` names the keys that work before
one is picked. A game with no picker returns its layout from
`GameData::default_layout`: every profile that never picked one plays
with it (a game on the short path gets its keymap file's first).

## Targets without a keyboard

A target `shuyi.ron` lists that has no keyboard (a handheld) plays with
the buttons of the keymap file's table named after it, `targets: {
"steam-deck": { "Up": ["DpadUp"], … } }`. `cargo shuyi check --target
<id>` then checks every screen's required actions against that target's
buttons. When they don't fit, redesign the screen: the engine never
folds actions onto fewer buttons to make a game fit.

## A game that takes no controller

A game played with its keys and the pointer alone (an idle game, a text
game) says so once, where it is built: `.no_controller()` on the `BasicGame`
its `game()` returns (the short path), or
`fn takes_controller(&self) -> bool { false }` in a `GameData` of its
own. Then:

- the Key bindings screen shows keys alone, with no row to switch to the
  buttons, and closes once each required action has a key;
- text that names an action names its key, whatever the player last
  touched;
- the keymap file keeps its `pad` table, with `[]` for each action. A
  button it still binds still acts: the statement hides the buttons, it
  doesn't turn them off;
- `cargo shuyi check --target <id>` checks no buttons, and fails with
  `SH3027` on a target that has no keyboard, which nothing plays the
  game on.

A screen of the game's own that shows controller help asks
`ctx.shows_controller()`: `false` only for such a game on a target with
a keyboard.

## Tests

- A screen's unit tests feed it a `FrameInput` of actions
  (`FrameInput::new(actions, dt, held)`).
- Harness scripts (`h.keys("Enter Right")`, `--script "Enter Right"`)
  press the game's default keys by the Harness's names, and
  `h.pad("South")` presses buttons by place. `h.act(action)` presses an
  action's own key. `h.click_text("Play")` clicks a menu row by its
  words; `h.point(x, y)` and `h.click(x, y)` take console pixels, as
  `h.double_click(x, y)` and `h.hold_at(x, y, seconds)` do,
  `h.wheel(notches)` and `h.wheel_x(notches)` turn the wheel, and
  `h.cursor_shape()` is the cursor's shape in the last frame.
- A test of rebinding rebinds in the test, then presses the new key.

## Before you push input work

`cargo shuyi lint`, among the checks before a push (`shuyi-gates`),
fails the common ways code and text name a key or button (`SH2101`: a
`Key::` in the game's code outside its tests; "press F", "[F]",
`Shift+` or `WASD` in player text). It is a partial check: a key type
used under another name (`use … Key as InputKey;`, then
`InputKey::Space`) and prose such as "Space to end your turn" pass it.
What no gate fails:

- [ ] No key or button is named in the game's code outside its tests.
- [ ] No key name in player text; `{Action}` placeholders name them.
- [ ] Every new or changed screen declares its actions: `cargo shuyi
      check --target all` only warns on a screen that declares none, so
      read its warnings.
- [ ] It works with a rebound key, and with no key for an optional action.
- [ ] Text that names a key reads right on a controller.

## When it fails

Branch on the `code`, never the message (`cargo shuyi explain <code>`):

- `SH2101`: code or text names a key. React to an action, or put an
  `{Action}` placeholder in the text.
- `SH2001`, `SH2008` (from `check`): the keymap file doesn't read, or
  names an action, key or button that isn't one, or the language file
  has a capitalized `{Name}` that is no action nor `{Cursor}` (a value a
  screen passes is lowercase); the error gives its line.
- `SH3003`: no such target, or the target profiles don't load.
- `SH3027`: the game takes no controller and the target has no keyboard.
  Take the target out of `shuyi.ron`'s `targets`, or drop the game's
  `no_controller` and give the target its buttons.
- A `check --target` problem names the screen, the action and the
  target's inputs: bind the action to a button the target has, or
  change the screen.

## Worked example

[`example.ron`](example.ron) runs on a new `grid` game: `Right` steps
the piece; the keymap file then binds Right to `l` and Cancel to `q`,
and with no change to the code `l` steps it, `Right` doesn't, the help
line names `q`, and `q` goes back to the title; a key named in the
stage's text fails `lint` with `SH2101`, an `{Cancel}` placeholder
fixes it, and `check --target all` passes.

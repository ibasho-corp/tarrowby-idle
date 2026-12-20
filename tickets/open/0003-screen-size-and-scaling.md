---
id: "0003"
title: The screen's size and how it scales
type: design-decision
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: decision
completed:
---

# 0003 — The screen's size and how it scales

## Context

The game draws on a grid of text cells with pixel bars and icons over it.
The proposal is a 960×540 canvas of 6×12-pixel cells (160×45 cells) with
a small crisp font, scaled by whole numbers (2× on a 1080p monitor, 4× on
4K), so every pixel stays sharp; the fallback is 1280×720 scaled to fit
the window ([`docs/architecture.md`](../../docs/architecture.md) §13.5,
§17 D02; [`docs/design/ui.md`](../../docs/design/ui.md)). Ticket 0401
proves the default with `cargo shuyi frame-png` pictures and switches to
the fallback by itself if the proof fails.

**Work proceeds on the default.** Pictures for this question come from
0401's proof (private repository, `docs/pictures/`).

**From 0401 (2026-12-19): the game runs on the fallback for now.** The
Terminus 12 font the default (A) needs isn't in the repository yet, and
fetching it waits for Nick's OK, so 0401 switched to the fallback's size
by itself: 1280×720, 160×45 cells of 8×16, the Terminus 16 already
shipped. Its scale stays whole steps (`integer`), since a game on the
engine's short path can't make `fit` its default yet (`engine-notes.md`);
`fit` is the player's choice in the options. 0401's picture shows this
size; one of A follows the font. Nothing else names the size (the layout
reads the buffer's), so either answer is a small change.

## Nick input

**Decision.** Asked with `ask-nick`, with 0401's pictures:

### How big is the game's screen, and how does it grow with the window?

**A. A small sharp canvas, scaled by whole steps — like Stardew Valley's pixel zoom** *(default)*
960×540 at 6×12 cells, 2× on 1080p and 4× on 4K: crisp pixels, dense
text, black bars on odd window sizes. Fits about 32 bank slots per row
group and four action cards per row.

**B. A larger canvas that stretches to fit — like Melvor Idle's browser layout**
1280×720 at 8×16 cells, scaled smoothly to any window: bigger, easier
text, never a black bar, but pixels blur at odd sizes.

**C. The canvas grows with the window — like a desktop app**
More cells on bigger monitors, so more cards and slots show at once. Not
available from the engine yet (engine tickets 3231, 2376); it would wait.

**My recommendation:** A — the earthy pixel look stays crisp and the
dense text suits an idle game full of numbers; B stays as an option in
Settings.

**Or describe your own.**

## Scope

**In:**
- Ask with 0401's pictures; record the answer in `docs/design/ui.md`;
  update `docs/design/README.md`.
- If the answer is A: a follow-up `04xx` ticket adding Terminus 12
  (`ter-u12n.bdf`, its license row), baking the atlas and switching
  `CONSOLE` and `shuyi.ron`'s targets to 960×540 (small: the layout reads
  the buffer's size). If B: none, the game is on it already (0401).

**Out (do not do):**
- Layout code; C before the engine has it (an engine request needs
  Nick's OK, `engine-change`).

## Implementation steps

1. Ask; record; file the follow-up if needed.

Estimated size: about 60 changed lines.

## Acceptance criteria

- [ ] `docs/design/ui.md` records the size and scaling as decided.
- [ ] The GDD part this changes is updated (`private/docs/gdd/`, AGENTS.md rule 11), or the ticket changes no game system.
- [ ] All gates in the `run-gates` skill pass.

## Tests required

- None.

## Completion notes

*(Filled in by the session that completes the ticket.)*

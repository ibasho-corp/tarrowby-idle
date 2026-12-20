# ADR-0007: Saves are a string-keyed envelope with value migrations

- **Status:** Accepted
- **Date:** 2026-12-19
- **Related tickets:** 0001, 0207, 0402

## Context

Idle saves live for months, across content and code versions, on the web
in `localStorage` and on desktop. The engine has profile storage but no
save migration or slot rotation yet (engine 2110, 3276, 3611), and wall
time must come from one place.
([`docs/architecture.md`](../architecture.md) §12, §13.2, §13.3.)

## Decision

1. `SaveFile { version, made, saved_at_ms, newest_wall_ms, hash, world:
   WorldDto, orphans }` as compact RON in `save_auto`, rotated to
   `save_prev`, summarised in `save_head`, per engine profile.
2. Older versions migrate as `ron::Value -> ron::Value` steps proved by
   golden fixtures; renames are content data; unknown ids go to `orphans`
   and are written back; a newer save is refused untouched.
3. Wall time is read only in `crates/game/src/clock.rs`
   (`miniquad::date::now()`, installed by the binary; tools and tests
   have no clock) and enters the rules only as `Away { seconds }`.

## Consequences

- Content can rename or remove ids without losing saves.
- Every system writes its own `to_dto`/`from_dto`.
- Version 1 is frozen at the first playtest build Nick keeps; before
  that, no compatibility is promised.
- `clock.rs` is an engine workaround, removed when the engine gives wall
  time (P1 + 2794).

## Alternatives considered

- **Serialise `World` directly** — dense ids on disk; any content change
  corrupts saves.
- **Typed migration structs per version** — heavy; engine 2110 will give
  one later.

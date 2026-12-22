---
name: engine-change
description: Use when a game ticket needs the engine changed, engine-friction says "engine feature" or "engine ergonomics", a ticket waits on an `engine#NNNN`, or an engine feature the game needs isn't ticketed yet. Covers asking Nick, an engine PR then the pin move, or an engine ticket and a marked workaround. Not for judging code size (engine-friction).
metadata:
  version: "1.0"
---

# Change the engine from the game

The engine's code lives in its own repository,
[`ibasho-corp/shuyi-engine`](https://github.com/ibasho-corp/shuyi-engine).
The game builds on one engine commit, the **pin**: the `rev` of every
engine crate in the root `Cargo.toml` (`shuyi`, `shuyi-cli`, `shuyi-app`,
`shuyi-assets` and the `quad-alsa-sys` patch, all the same commit). An
engine change is never a reason to wait: do it now, or ship the game with
a marked workaround and let the engine catch up.

Words used here:

- **the checkout**: `shuyi-engine/` inside the game's working folder, a
  clone of the engine's repository, git-ignored by the game.
- **the patch**: `.cargo/engine-patch.toml`, git-ignored, which points the
  engine's crates at the checkout. Ticket 0104 brings `cargo xtask engine
  [--off]`, which makes and removes both; until then, by hand (§3).
- **engine#NNNN**: an engine ticket, in a game ticket's `blocked_by` or
  text. The engine names game tickets the other way round: `game#NNNN`.

## 1. Is it an engine change at all?

Both tests must pass. If either fails, it is a game change: do it in the
game (`engine-friction` outcome 3). First check the engine doesn't have it
already: `cargo shuyi docs <the job>` searches the pinned engine's docs,
skills and examples.

1. **What goes where:** *would a platformer or a farming game want this
   unchanged?* → engine. *Would another idle or incremental game?* → an
   engine kit or module, also in the engine's repository. Otherwise →
   game. When unsure, game.
2. **The leak test:** the engine change names no skill, item, material,
   creature, recipe or id from this game's data. If a generic shape sits
   under a game-shaped one, the engine gets the generic shape and the
   game wraps it ("the woodcutting page" is game; "a list of timed actions
   with a progress bar and a reward line" is engine; "offline progress for
   these skills" is game; "advance a deterministic simulation by N ticks,
   in chunks, with a cap" is engine).

A split is judged row by row: run both tests on each piece, not on the
whole. Write the change in one sentence in the generic shape before going
on: the engine ticket needs it.

**Already ticketed?** Search the engine's tickets before writing one:

```bash
gh api repos/ibasho-corp/shuyi-engine/contents/tickets/open --jq '.[].name' | grep -i '<word>'
gh search issues --repo ibasho-corp/shuyi-engine '<words>'
```

A match goes in the game ticket's `blocked_by` as `engine#NNNN`, and in
`docs/ROADMAP.md`'s *Requests to Shuyi Engine*.

## 2. Ask Nick, then now or later

Every engine step (an engine ticket, an engine PR, a change to an open
engine ticket) waits for Nick's OK: ask him with the one-sentence change
from step 1. Until he answers, carry on with the marked workaround below.

**With his OK, do it now, in this session,** when the engine change is
one PR's worth or less and no larger than the game ticket itself: §3.

**Otherwise, a ticket and a follow-up**, in this order:

1. **Write the engine ticket** in the engine's repository (the checkout,
   or any clone of it), following its `write-ticket` skill
   (`shuyi-engine/.claude/skills/write-ticket/SKILL.md`; read it as a
   file), section "A request from the game"; `game#NNNN` names this game
   ticket. Commit it on a branch of its own and open a PR for it alone
   (title `Ticket NNNN: <title>`). Add a line to `docs/ROADMAP.md`'s
   *Requests to Shuyi Engine*.
2. **Ship this game ticket with the workaround.** Mark each workaround
   line or block `// engine-friction: engine#NNNN`.
3. **Write the game follow-up ticket** (`write-ticket`) that deletes the
   workaround and moves the pin: `blocked_by: ["engine#NNNN"]`.

## 3. Doing it now

1. **The checkout and the patch.** Clone the engine at the pin into the
   game's folder, then write `.cargo/engine-patch.toml` with absolute
   paths to the checkout's crates:

   ```bash
   git clone https://github.com/ibasho-corp/shuyi-engine shuyi-engine
   git -C shuyi-engine switch --detach <the pin's rev>
   ```

   ```toml
   [patch."https://github.com/ibasho-corp/shuyi-engine"]
   shuyi = { path = "D:/wurmvor-idle/shuyi-engine/crates/shuyi" }
   shuyi-cli = { path = "D:/wurmvor-idle/shuyi-engine/crates/cli" }
   shuyi-app = { path = "D:/wurmvor-idle/shuyi-engine/crates/app" }
   shuyi-assets = { path = "D:/wurmvor-idle/shuyi-engine/crates/assets" }
   ```

   Build and test with `--config .cargo/engine-patch.toml` on each cargo
   command (the `cargo shuyi` alias too). Check the paths with `cargo
   shuyi docs` or the engine's `Cargo.toml`; ticket 0104 replaces this
   step with one command.
2. **The engine branch.** The engine's rules are its own: read
   `shuyi-engine/AGENTS.md` and its `work-ticket` skill (as files). Then
   branch from the engine's `main`: `git -C shuyi-engine switch main &&
   git -C shuyi-engine pull --ff-only && git -C shuyi-engine switch -c
   t<NNNN>-<slug>`. If the change has no engine ticket yet, write it first
   on this branch. If the engine's `main` is past the pin, the game may
   need small fixes to build on it: they belong to this game PR.
3. **Develop both sides against the patch.** Commit the engine side with
   `git -C shuyi-engine commit` in the engine's style.
4. **The engine's gates**, inside the checkout, in a subshell so Cargo
   reads the engine's own `.cargo/` settings: `(cd shuyi-engine && cargo
   test --workspace --locked --no-fail-fast)`, and the rest of its
   `run-gates` skill.
5. **The engine PR:** `git -C shuyi-engine push -u origin t<NNNN>-<slug>`,
   then `gh pr create --repo ibasho-corp/shuyi-engine --base main --head
   t<NNNN>-<slug> --title "[NNNN] <title>" --body-file <file>`, from the
   game's folder. The body names the game ticket (`game#NNNN`) and says
   the engine PR merges first. It is squash-merged, by Nick.
6. **When the engine PR has merged**, move the pin to the engine's
   `main`, never to the branch commit: delete `.cargo/engine-patch.toml`,
   set every engine `rev` in `Cargo.toml` to the merge commit, run
   `cargo update -p shuyi` (and the other engine crates) so `Cargo.lock`
   follows, and run the game's gates (`run-gates`) on the new pin. The
   move passes every engine PR between the old pin and the new one, not
   only yours: read `cargo shuyi changes` (the template's
   `engine-changes.yml` runs it weekly) for what changed. Re-copy the
   engine's skill pack at the new pin (ticket 0109). Run `cargo shuyi mcp
   --ready` so the next MCP call doesn't wait for a compile.
7. **The game PR** goes up after the pin moves. CI never has the patch,
   so the game builds on the old pin until then: never merge a game PR
   built only against the patch.

## 4. Link the two PRs

- The engine PR's body names the game ticket and the game PR when it
  exists: `ibasho-corp/tarrowby-idle#N`.
- The game PR's body names the engine PR, `ibasho-corp/shuyi-engine#N`,
  and says it moves the pin to that PR's merge.
- **No bare `@word`** in either PR, commit or comment: backticks or no `@`.

## Don'ts

- Don't put a game concept in the engine to make step 1 come out "engine".
- Don't pin a branch commit or an unmerged commit.
- Don't commit the game with the patch on, and don't commit
  `shuyi-engine/` (both are git-ignored).
- Don't make two engine PRs that touch the same files at the same time.
- Don't let the engine block the game ticket: do it now, or ship the
  marked workaround and follow up.
- Don't take an engine step without Nick's OK.

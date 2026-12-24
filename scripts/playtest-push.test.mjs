// The tests of playtest-push.mjs: `node --test scripts/playtest-push.test.mjs`.

import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { compareVersions, main, newestOnPage } from "./playtest-push.mjs";

const PAGE = { ITCH_PLAYTEST_PROJECT: "someone/a-page" };

/** What `butler --json status` prints for these channels (butler 15.32.0,
 * `cmd/status/status.go`). */
function status(channels) {
  const log = { type: "log", level: "info", message: "hello", time: 1 };
  const result = { type: "result", time: 1, value: { target: "someone/a-page", channels } };
  return `${JSON.stringify(log)}\n${JSON.stringify(result)}\n`;
}

const head = (name, userVersion) => ({ name, head: { id: 1, state: "completed", version: 3, userVersion } });

/** A folder like a build's, gone when the test ends. */
function build(t, target, version, extra = {}) {
  const folder = mkdtempSync(join(tmpdir(), "playtest-"));
  t.after(() => rmSync(folder, { recursive: true }));
  const program = `\0\0com.ibasho.tarrowby${version}tarrowby\0`;
  const files = target === "web" ? { "index.html": "", "game.wasm": program } : { "game.exe": program };
  for (const [name, text] of Object.entries({ ...files, "music/a.ogg": "", ...extra })) {
    if (text === null) continue;
    mkdirSync(dirname(join(folder, name)), { recursive: true });
    writeFileSync(join(folder, name), text);
  }
  return folder;
}

/** Runs the command against a page that answers `answer`. */
function run(args, answer, env = PAGE) {
  const calls = [];
  const said = [];
  const butler = (given) => {
    calls.push(given);
    if (answer instanceof Error) throw answer;
    return answer;
  };
  const code = main(args, env, butler, (line) => said.push(line));
  return { code, said: said.join("\n"), pushes: calls.filter((call) => call[0] === "push") };
}

test("versions are ordered by number, not by letter", () => {
  const row = ["0.4.0", "0.5.0-beta.2", "0.5.0-beta.10", "0.5.0", "0.5.1", "0.10.0", "1.0.0"];
  for (let i = 0; i < row.length; i += 1) {
    for (let j = 0; j < row.length; j += 1) {
      assert.equal(compareVersions(row[i], row[j]), Math.sign(i - j), `${row[i]} and ${row[j]}`);
    }
  }
  assert.equal(compareVersions("0.5.0+abc1234", "0.5.0"), 0);
  assert.throws(() => compareVersions("0.5", "0.5.0"));
});

test("an older build is held back, and the run stays green", (t) => {
  const folder = build(t, "web", "0.4.0");
  const { code, said, pushes } = run(["web", folder, "--push"], status([head("web", "0.6.0+abc1234")]));
  assert.equal(code, 0);
  assert.equal(pushes.length, 0);
  assert.match(said, /The page has 0\.6\.0\+abc1234, this build is 0\.4\.0: not pushed/);
});

test("the same version and a newer one are pushed", (t) => {
  for (const version of ["0.5.0", "0.6.0"]) {
    const folder = build(t, "windows", version);
    const args = ["windows", folder, "--push", "--commit", "0123456789"];
    const { code, pushes } = run(args, status([head("windows", "0.5.0")]));
    assert.equal(code, 0);
    assert.deepEqual(pushes, [["push", folder, "someone/a-page:windows", "--userversion", `${version}+0123456`]]);
  }
});

test("a page with no build yet is pushed to", (t) => {
  const folder = build(t, "web", "0.5.0");
  for (const channels of [[], [{ name: "web" }]]) {
    assert.equal(run(["web", folder, "--push"], status(channels)).pushes.length, 1);
  }
});

test("a newer build on the other channel, or still being processed, counts", (t) => {
  const folder = build(t, "windows", "0.4.0");
  const pending = { ...head("windows", "0.3.0"), pending: { state: "processing", userVersion: "0.6.0" } };
  for (const channels of [[head("web", "0.6.0")], [pending]]) {
    const { code, pushes } = run(["windows", folder, "--push"], status(channels));
    assert.deepEqual([code, pushes.length], [0, 0]);
  }
});

test("a build older than what players had from the start is held back", (t) => {
  const args = (version) => ["web", build(t, "web", version), "--push", "--at-least", "0.5.0"];
  assert.deepEqual([run(args("0.3.1"), status([])).code, run(args("0.3.1"), status([])).pushes.length], [0, 0]);
  assert.equal(run(args("0.5.0"), status([])).pushes.length, 1);
});

test("a page that can't be read is not pushed to", (t) => {
  const folder = build(t, "web", "9.0.0");
  const error = '{"type":"error","message":"invalid key"}\n';
  const answers = [new Error("offline"), "", error, status(null), status([head("web", "")]), status([head("web", "7")])];
  for (const answer of answers) {
    const { code, pushes, said } = run(["web", folder, "--push"], answer);
    assert.deepEqual([code, pushes.length], [1, 0], said);
  }
  assert.throws(() => newestOnPage("| web | #1 | 0.5.0 |"));
});

test("a dry run pushes nothing", (t) => {
  const folder = build(t, "web", "0.5.0");
  const read = run(["web", folder], status([head("web", "0.4.0")]));
  assert.deepEqual([read.code, read.pushes.length], [0, 0]);
  assert.match(read.said, /the page has 0\.4\.0; --push would push 0\.5\.0/);
  const blind = run(["web", folder], new Error("never asked"), {});
  assert.deepEqual([blind.code, blind.pushes.length], [0, 0]);
});

test("what isn't a player's build is refused", (t) => {
  const wrong = [
    { "music/a.ogg": null },
    { "index.html": null },
    { "game.debug": "" },
    { "game.wasm": "com.ibasho.tarrowby0.5.0tarrowby cheat_away_1h" },
    { "game.wasm": "no version" },
  ];
  for (const extra of wrong) {
    const folder = build(t, "web", "0.5.0", extra);
    const { code, pushes } = run(["web", folder, "--push"], status([]));
    assert.deepEqual([code, pushes.length], [1, 0], JSON.stringify(extra));
  }
  const folder = build(t, "web", "0.5.0");
  assert.equal(run(["web", folder, "--push", "--version", "0.6.0"], status([])).code, 1);
  assert.equal(run(["linux", folder], status([])).code, 2);
});

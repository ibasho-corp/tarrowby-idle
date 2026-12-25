// Pushes one build to the playtest page on itch.io (docs/releasing.md),
// unless the page holds a newer version: a save made in a newer version must
// never meet an older build. playtest-itch.yml and a person run the same file.
//
//   node scripts/playtest-push.mjs <web|windows> <folder> [--push]
//        [--project <user>/<project>] [--version <x.y.z>] [--commit <id>]
//        [--at-least <x.y.z>]
//   node scripts/playtest-push.mjs source <repository> --at-least <x.y.z>
//
// Without --push it is a dry run: it checks the build, reads the page if it
// can, and says what a push would do. The project is ITCH_PLAYTEST_PROJECT's
// unless given; butler is BUTLER's path, else the one on the PATH, logged in
// (`butler login`) or with BUTLER_API_KEY. The build's version is read from
// its program; --version is for a program that doesn't say it. --at-least is
// the oldest version that may go out: a build uploaded by hand on the site is
// on no channel, so butler can't tell that the page has it.
//
// `source` asks the same before a build is made, from the version the sources
// name, and writes `build=true` or `build=false` to GITHUB_OUTPUT.
//
// It ends green when it pushed, on a dry run, and when the page is newer; it
// fails on a build that isn't one for players and when it can't read what the
// page holds, and pushes nothing then.

import { execFileSync } from "node:child_process";
import { appendFileSync, existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const SEMVER = /^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?(?:\+[0-9A-Za-z.-]+)?$/;

/** -1, 0 or 1: the order of two versions, by semver's rules (what follows a
 * `+` doesn't count). Throws on a text that isn't a version. */
export function compareVersions(a, b) {
  const [left, right] = [a, b].map((text) => {
    const parts = SEMVER.exec(text);
    if (!parts) throw new Error(`\`${text}\` isn't a version`);
    return parts;
  });
  for (const i of [1, 2, 3]) {
    const order = Math.sign(Number(left[i]) - Number(right[i]));
    if (order) return order;
  }
  if (left[4] === right[4]) return 0;
  // A version before its release (`1.0.0-beta`) is older than the release.
  if (!left[4]) return 1;
  if (!right[4]) return -1;
  const [ours, theirs] = [left[4].split("."), right[4].split(".")];
  for (let i = 0; i < Math.max(ours.length, theirs.length); i += 1) {
    const [x, y] = [ours[i], theirs[i]];
    if (x === y) continue;
    if (x === undefined) return -1;
    if (y === undefined) return 1;
    const [nx, ny] = [x, y].map((part) => /^\d+$/.test(part));
    if (nx && ny) return Math.sign(Number(x) - Number(y));
    if (nx !== ny) return nx ? -1 : 1;
    return x < y ? -1 : 1;
  }
  return 0;
}

/** The newest version on the page, from what `butler --json status` printed:
 * null when nothing was pushed yet. Every channel counts, the builds itch.io
 * is still working on too, since a save goes from the web to Windows by
 * export and import. Throws on anything it can't read. */
export function newestOnPage(output) {
  let channels;
  for (const line of output.split(/\r?\n/)) {
    let message;
    try {
      message = JSON.parse(line);
    } catch {
      continue;
    }
    if (message?.type === "result") channels = message.value?.channels;
  }
  if (!Array.isArray(channels)) throw new Error("butler's answer has no list of channels");
  let newest = null;
  for (const channel of channels) {
    for (const build of [channel.head, channel.pending]) {
      if (!build) continue;
      const version = build.userVersion;
      if (!version) throw new Error(`the build on \`${channel.name}\` has no version`);
      if (compareVersions(version, newest ?? version) >= 0) newest = version;
    }
  }
  return newest;
}

/** The version the program holds: its app id, version and save folder lie
 * side by side in it (`app_info.rs`). null when they don't. */
export function versionIn(program) {
  const found = /com\.ibasho\.tarrowby(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+?)?)tarrowby/.exec(
    program.toString("latin1"),
  );
  return found && found[1];
}

/** The version a build of these sources will have: `shuyi.ron`'s `app` names
 * it, else `Cargo.toml`'s workspace does. null when neither does. */
export function versionOfSources(shuyi, cargo) {
  const app = /^ {4}app: \($(.*?)^ {4}\),$/ms.exec(shuyi.replaceAll("\r", ""))?.[1] ?? "";
  const named = /^ *version: *"([^"]+)"/m.exec(app);
  if (named) return named[1];
  const shared = /^\[workspace\.package\]$(.*?)(?=^\[|$(?![^]))/ms.exec(cargo.replaceAll("\r", ""))?.[1] ?? "";
  return /^version *= *"([^"]+)"/m.exec(shared)?.[1] ?? null;
}

/** Why the folder isn't a build for players, a line each, and its version. */
export function inspect(target, folder) {
  if (!existsSync(folder)) return { problems: [`there is no folder ${folder}`], version: null };
  const files = readdirSync(folder, { recursive: true }).map((file) => String(file).replaceAll("\\", "/"));
  const problems = [];
  const kind = target === "web" ? ".wasm" : ".exe";
  const programs = files.filter((file) => file.endsWith(kind));
  if (programs.length !== 1) problems.push(`it holds ${programs.length} ${kind} files, not one`);
  if (target === "web" && !files.includes("index.html")) problems.push("it has no index.html at its top");
  if (!files.some((file) => /^music\/.+\.ogg$/.test(file))) {
    problems.push("it has no music: it was built without the private files");
  }
  for (const file of files.filter((name) => name.endsWith(".debug"))) {
    problems.push(`${file} is a debug file, which no player may get`);
  }
  let version = null;
  if (programs.length === 1) {
    const program = readFileSync(join(folder, programs[0]));
    if (program.includes("cheat_away_1h")) problems.push("its program has the cheats in it");
    version = versionIn(program);
  }
  return { problems, version };
}

function options(args) {
  const read = { push: false, plain: [] };
  for (let i = 0; i < args.length; i += 1) {
    if (args[i] === "--push") read.push = true;
    else if (["--project", "--version", "--commit", "--at-least"].includes(args[i])) {
      read[args[i].slice(2)] = args[i + 1];
      i += 1;
    } else read.plain.push(args[i]);
  }
  return read;
}

/** Runs the command and gives its exit code. `butler(args, show)` runs butler
 * and gives what it printed. */
export function main(args, env, butler, say) {
  const { plain, push, commit, ...given } = options(args);
  const [target, folder] = plain;
  const source = target === "source" && given["at-least"];
  if (plain.length !== 2 || !(source || ["web", "windows"].includes(target))) {
    say("usage: node scripts/playtest-push.mjs <web|windows> <folder> [--push] [--project <user>/<project>]");
    return 2;
  }
  const fail = (text) => {
    say(`${env.GITHUB_ACTIONS ? "::error::" : "error: "}${text}`);
    return 1;
  };
  const note = (text) => say(`${env.GITHUB_ACTIONS ? "::notice::" : ""}${text}`);

  const tooOld = (version) => {
    const oldest = given["at-least"];
    if (!oldest || compareVersions(version, oldest) >= 0) return false;
    note(`Players have ${oldest} already, this build is ${version}: not pushed.`);
    return true;
  };

  if (source) {
    const [shuyi, cargo] = ["shuyi.ron", "Cargo.toml"].map((file) => readFileSync(join(folder, file), "utf8"));
    const version = versionOfSources(shuyi, cargo);
    if (!version || !SEMVER.test(version)) return fail("shuyi.ron and Cargo.toml don't say the game's version");
    const old = tooOld(version);
    if (!old) say(`The sources are ${version}: to build.`);
    if (env.GITHUB_OUTPUT) appendFileSync(env.GITHUB_OUTPUT, `build=${!old}\n`);
    return 0;
  }

  const build = inspect(target, folder);
  if (build.problems.length) return fail(`${folder} isn't a ${target} build to push: ${build.problems.join("; ")}`);
  if (build.version && given.version && build.version !== given.version) {
    return fail(`the program in ${folder} is ${build.version}, not ${given.version}: build it again`);
  }
  const version = build.version ?? given.version;
  if (!version || !SEMVER.test(version)) return fail(`${folder} doesn't say its version: give it with --version`);
  say(`${folder}: a ${target} build of ${version}`);

  if (tooOld(version)) return 0;

  const project = given.project ?? env.ITCH_PLAYTEST_PROJECT;
  if (!project) {
    if (push) return fail("which page? Give --project <user>/<project>, or set ITCH_PLAYTEST_PROJECT");
    say("Dry run: no project given, so the page wasn't read. Nothing was pushed.");
    return 0;
  }
  if (!/^[\w-]+\/[\w-]+$/.test(project)) return fail(`\`${project}\` isn't <user>/<project>`);

  let live;
  try {
    live = newestOnPage(butler(["--json", "status", project], false));
  } catch (error) {
    return fail(`what ${project} holds couldn't be read, so nothing was pushed: ${error.message}`);
  }
  if (live !== null && compareVersions(version, live) < 0) {
    note(`The page has ${live}, this build is ${version}: not pushed.`);
    return 0;
  }
  const channel = `${project}:${target}`;
  const name = commit ? `${version}+${commit.slice(0, 7)}` : version;
  const before = live === null ? "nothing yet" : live;
  if (!push) {
    say(`Dry run: the page has ${before}; --push would push ${name} to ${channel}.`);
    return 0;
  }
  try {
    butler(["push", folder, channel, "--userversion", name], true);
  } catch (error) {
    return fail(`butler push failed: ${error.message}`);
  }
  note(`Pushed ${name} to ${channel}; the page had ${before}.`);
  return 0;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const butler = (args, show) =>
    execFileSync(process.env.BUTLER || "butler", args, {
      encoding: "utf8",
      stdio: ["ignore", show ? "inherit" : "pipe", "inherit"],
    });
  process.exitCode = main(process.argv.slice(2), process.env, butler, console.log);
}

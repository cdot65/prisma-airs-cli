#!/usr/bin/env node
// Publishes the npm packages that scripts/npm-package.sh staged: the three platform
// versions first, the launcher last. .github/workflows/publish.yml runs it on the GitHub
// mirror with npm trusted publishing; docs/RELEASING.md §7 is the guide and also covers
// running it by hand. USAGE below holds the usage text.
//
// A run can be repeated after a failure: a version the registry already holds with the
// same integrity is skipped, and one that differs stops the run before anything is
// published. Node's standard library only, so nothing is installed to run it.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const NAME = "@cdot65/prisma-airs-cli";
const PLATFORMS = ["darwin-arm64", "linux-x64", "linux-arm64"];
// The dist-tag of the platform versions. npm needs a tag for each publish, and neither
// `latest` nor `next` may ever name a version that holds only a binary.
const PLATFORM_TAG = "platform";
const COMMANDS = ["airs", "airs-cli", "scm"];

const USAGE = `  scripts/npm-publish.mjs check   [options] <tag>
  scripts/npm-publish.mjs publish [options] --staged <dir> [--dry-run] <tag>
  scripts/npm-publish.mjs install [options] <tag>

  check     the tag is v<semver>, names the version in Cargo.toml and is not older than
            the registry's latest (nor, for a pre-release, than its next)
  publish   check, then publish what is missing: the platform versions with the dist-tag
            ${PLATFORM_TAG}, then the launcher with latest (a pre-release: next), and wait
            until the registry shows them; a stable release then moves next as well, when
            the credential allows it
  install   install the version into an empty prefix and run each command's --version

  <tag>                      the release tag (e.g. v8.0.0)
  --staged <dir>             the output of scripts/npm-package.sh
  --dry-run                  run every check and print what would be published
  --prerelease <true|false>  what the GitHub release says; it must agree with the version
  --registry <url>           default https://registry.npmjs.org/ (http only on 127.0.0.1)
  --manifest <file>          default Cargo.toml of this checkout
  --wait <seconds>           how long to wait for the registry (default 600)

  npm reads no user configuration unless npm_config_userconfig names one.
`;

class UsageError extends Error {}
class Failure extends Error {}

// --- arguments ----------------------------------------------------------------------

function parseArguments(argv) {
  const options = { registry: "https://registry.npmjs.org/", manifest: path.join(ROOT, "Cargo.toml"), wait: "600" };
  const valued = new Set(["staged", "prerelease", "registry", "manifest", "wait"]);
  const seen = new Set();
  const positional = [];
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (!arg.startsWith("-")) {
      positional.push(arg);
      continue;
    }
    const name = arg.slice(2);
    if (!arg.startsWith("--") || !(valued.has(name) || name === "dry-run")) {
      throw new UsageError(`unknown option: ${JSON.stringify(arg)}`);
    }
    if (seen.has(name)) {
      throw new UsageError(`${arg} given more than once`);
    }
    seen.add(name);
    if (name === "dry-run") {
      options.dryRun = true;
      continue;
    }
    i += 1;
    if (!argv[i] || argv[i].startsWith("-")) {
      throw new UsageError(`${arg} needs a value`);
    }
    options[name] = argv[i];
  }
  const [command, tag] = positional;
  if (!["check", "publish", "install"].includes(command)) {
    throw new UsageError("the first argument must be check, publish or install");
  }
  if (positional.length !== 2) {
    throw new UsageError("needs exactly one tag");
  }
  if ((command === "publish") !== (options.staged !== undefined)) {
    throw new UsageError("publish needs --staged <dir>, and only publish takes it");
  }
  if (options.dryRun && command !== "publish") {
    throw new UsageError("only publish takes --dry-run");
  }
  if (options.prerelease !== undefined && !["true", "false"].includes(options.prerelease)) {
    throw new UsageError("--prerelease must be true or false");
  }
  if (!/^\d{1,5}$/.test(options.wait)) {
    throw new UsageError("--wait must be a number of seconds");
  }
  const registry = URL.canParse(options.registry) ? new URL(options.registry) : undefined;
  if (!registry || !(registry.protocol === "https:" || (registry.protocol === "http:" && registry.hostname === "127.0.0.1"))) {
    throw new UsageError("--registry must be an https URL (http only on 127.0.0.1)");
  }
  return { ...options, command, tag, registry: registry.href.replace(/\/*$/, "/"), wait: Number(options.wait) * 1000 };
}

// --- versions -----------------------------------------------------------------------

const NUMBER = "(?:0|[1-9]\\d*)";
const IDENTIFIER = `(?:${NUMBER}|\\d*[A-Za-z-][0-9A-Za-z-]*)`;
// Semantic versioning without build metadata, which npm drops.
const SEMVER = new RegExp(`^(${NUMBER})\\.(${NUMBER})\\.(${NUMBER})(?:-(${IDENTIFIER}(?:\\.${IDENTIFIER})*))?$`);

/** Semantic versioning precedence: negative, zero or positive. */
function compareVersions(left, right) {
  const parts = (version) => {
    const match = SEMVER.exec(version);
    if (!match) {
      throw new Failure(`the registry names ${JSON.stringify(version)}, which is not a semantic version`);
    }
    return { core: match.slice(1, 4).map(BigInt), pre: match[4]?.split(".") };
  };
  const a = parts(left);
  const b = parts(right);
  const order = (x, y) => (x < y ? -1 : x > y ? 1 : 0);
  for (let i = 0; i < 3; i += 1) {
    if (a.core[i] !== b.core[i]) return order(a.core[i], b.core[i]);
  }
  if (!a.pre || !b.pre) return (a.pre ? 0 : 1) - (b.pre ? 0 : 1);
  for (let i = 0; i < Math.min(a.pre.length, b.pre.length); i += 1) {
    const [x, y] = [a.pre[i], b.pre[i]];
    if (x === y) continue;
    const [nx, ny] = [/^\d+$/.test(x), /^\d+$/.test(y)];
    if (nx && ny) return order(BigInt(x), BigInt(y));
    if (nx !== ny) return nx ? -1 : 1;
    return order(x, y);
  }
  return a.pre.length - b.pre.length;
}

/** The version of the [package] table. */
function cargoVersion(file) {
  const table = /^\[package\][^\S\n]*\n((?:(?!\[).*(?:\n|$))*)/m.exec(readFileSync(file, "utf8"));
  const version = table && /^version\s*=\s*"([^"]*)"/m.exec(table[1]);
  if (!version) {
    throw new Failure(`${file} has no [package] version`);
  }
  return version[1];
}

// --- the registry --------------------------------------------------------------------

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** The package's versions and dist-tags, as npm install sees them. */
async function packument(registry) {
  const url = `${registry}${NAME.replace("/", "%2f")}`;
  let problem;
  for (let attempt = 0; attempt < 4; attempt += 1) {
    if (attempt > 0) await sleep(1000 * attempt);
    try {
      const response = await fetch(url, {
        headers: { accept: "application/vnd.npm.install-v1+json", "cache-control": "no-cache" },
        signal: AbortSignal.timeout(30_000),
      });
      if (response.ok) {
        const body = await response.json();
        if (!body?.["dist-tags"]?.latest || !body.versions) {
          throw new Failure(`${url} has no versions or no latest`);
        }
        return body;
      }
      problem = `HTTP ${response.status}`;
      if (response.status < 500 && response.status !== 429) break;
    } catch (error) {
      if (error instanceof Failure) throw error;
      problem = error.cause?.code ?? error.name;
    }
  }
  throw new Failure(`cannot read ${url} (${problem})`);
}

/** Whether the registry holds this package; a different one under its version fails. */
function isPublished(registryState, item) {
  const published = registryState.versions[item.version];
  if (!published) return false;
  if (published.dist?.integrity !== item.integrity) {
    throw new Failure(
      `${NAME}@${item.version} is already published with other contents or packed by another Node or platform:\n` +
        `  registry ${published.dist?.integrity}\n  staged   ${item.integrity}\n` +
        "A published version cannot be replaced: see docs/RELEASING.md §7, \"After a failure\".",
    );
  }
  return true;
}

/** Polls until `done(packument)` holds; returns whether it did. */
async function waitFor(options, limit, done) {
  const deadline = Date.now() + limit;
  for (;;) {
    if (done(await packument(options.registry))) return true;
    const left = deadline - Date.now();
    if (left <= 0) return false;
    await sleep(Math.min(5000, left));
  }
}

// --- npm ------------------------------------------------------------------------------

/** Runs npm away from any project configuration, without the user's unless asked for. */
function npm(options, scratch, args, extra = {}) {
  const empty = path.join(scratch, "npmrc");
  writeFileSync(empty, "");
  const result = spawnSync("npm", [...args, "--registry", options.registry], {
    cwd: scratch,
    env: { npm_config_userconfig: empty, ...process.env, npm_config_update_notifier: "false", ...extra },
    stdio: ["ignore", "inherit", "inherit"],
  });
  if (result.error) {
    throw new Failure(`cannot run npm: ${result.error.message}`);
  }
  return result.status === 0;
}

// --- commands ------------------------------------------------------------------------

async function check(options) {
  const version = options.tag.startsWith("v") ? options.tag.slice(1) : "";
  const match = SEMVER.exec(version);
  if (!match) {
    throw new Failure(`the tag ${JSON.stringify(options.tag)} is not v<semver>, like v8.0.0`);
  }
  const prerelease = match[4] !== undefined;
  const expected = cargoVersion(options.manifest);
  if (version !== expected) {
    throw new Failure(`the tag ${options.tag} does not name the version in Cargo.toml, ${JSON.stringify(expected)}`);
  }
  if (options.prerelease !== undefined && options.prerelease !== String(prerelease)) {
    throw new Failure(`${version} is ${prerelease ? "a" : "not a"} pre-release, but the GitHub release says otherwise`);
  }
  const tags = (await packument(options.registry))["dist-tags"];
  for (const tag of prerelease ? ["latest", "next"] : ["latest"]) {
    if (tags[tag] !== undefined && compareVersions(version, tags[tag]) < 0) {
      throw new Failure(`${version} is older than the published ${tag}, ${tags[tag]}`);
    }
  }
  console.log(`ok: ${options.tag} is the version in Cargo.toml and not older than latest (${tags.latest})`);
  return { version, tag: prerelease ? "next" : "latest" };
}

/** The four staged packages in publishing order, the launcher last. */
function stagedPackages(directory, version, tag) {
  const items = [...PLATFORMS.map((platform) => ({ version: `${version}-${platform}`, tag: PLATFORM_TAG })), { version, tag }];
  for (const item of items) {
    item.name = `cdot65-prisma-airs-cli-${item.version}.tgz`;
    item.file = path.resolve(directory, item.name);
  }
  const found = readdirSync(directory).filter((file) => file.endsWith(".tgz")).sort();
  if (JSON.stringify(found) !== JSON.stringify(items.map((item) => item.name).sort())) {
    throw new Failure(`${directory} does not hold exactly the four packages of ${version}`);
  }
  for (const item of items) {
    item.integrity = `sha512-${createHash("sha512").update(readFileSync(item.file)).digest("base64")}`;
    const manifest = spawnSync("tar", ["-xzOf", item.file, "package/package.json"], { encoding: "utf8" });
    const { name, version: packed } = manifest.status === 0 ? JSON.parse(manifest.stdout) : {};
    if (name !== NAME || packed !== item.version) {
      throw new Failure(`${item.name} is not ${NAME}@${item.version}`);
    }
  }
  return items;
}

async function publish(options, scratch) {
  const { version, tag } = await check(options);
  const items = stagedPackages(options.staged, version, tag);
  const launcher = items.at(-1);
  const platforms = items.slice(0, -1);
  // Every version is compared before the first publish.
  const before = await packument(options.registry);
  const missing = new Set(items.filter((item) => !isPublished(before, item)));

  const ensure = async (item) => {
    const label = `${NAME}@${item.version}`;
    if (!missing.has(item)) {
      console.log(`skip: ${label} is already published with the same integrity`);
      return;
    }
    if (options.dryRun) {
      console.log(`would publish: ${label} with the dist-tag ${item.tag} (${item.integrity})`);
      return;
    }
    console.log(`publish: ${label} with the dist-tag ${item.tag}`);
    const args = ["publish", item.file, "--tag", item.tag, "--access", "public", "--ignore-scripts"];
    if (npm(options, scratch, args)) return;
    // The upload may have been accepted although npm reported a failure.
    if (!(await waitFor(options, Math.min(options.wait, 30_000), (state) => isPublished(state, item)))) {
      throw new Failure(`npm publish failed for ${label}; fix the cause and run this again: it continues where it stopped`);
    }
    console.log(`ok: the registry has ${label} although npm publish failed`);
  };

  for (const item of platforms) await ensure(item);
  if (!options.dryRun && !(await waitFor(options, options.wait, (state) => platforms.every((item) => isPublished(state, item))))) {
    throw new Failure("the registry does not show every platform version yet, so the launcher was not published; run this again");
  }
  await ensure(launcher);
  if (options.dryRun) {
    console.log("dry run: nothing was published");
    return;
  }
  const visible = (state) => isPublished(state, launcher) && state["dist-tags"][tag] === version;
  if (!(await waitFor(options, options.wait, visible))) {
    throw new Failure(`the registry does not show ${NAME}@${version} as ${tag}; check: npm view ${NAME} dist-tags`);
  }
  console.log(`ok: ${tag} is ${NAME}@${version}`);
  if (tag === "latest") await moveNext(options, scratch, version);
}

/** `next` follows a stable release unless it names a newer pre-release. */
async function moveNext(options, scratch, version) {
  const { next } = (await packument(options.registry))["dist-tags"];
  if (next === undefined || compareVersions(next, version) >= 0) {
    console.log(`ok: next stays at ${next ?? "nothing"}`);
    return;
  }
  // Trusted publishing covers this only with npm 11.21 and "Allow npm dist-tag", so a
  // refusal is a warning: the release itself is complete.
  if (npm(options, scratch, ["dist-tag", "add", `${NAME}@${version}`, "next"])) {
    console.log(`ok: moved next from ${next} to ${version}`);
    return;
  }
  const message = `next still names ${next}: move it by hand with npm dist-tag add ${NAME}@${version} next (docs/RELEASING.md §7)`;
  console.log(process.env.GITHUB_ACTIONS === "true" ? `::warning::${message}` : `warning: ${message}`);
}

async function install(options, scratch) {
  const { version } = await check(options);
  const deadline = Date.now() + options.wait;
  let prefix;
  for (let attempt = 1; ; attempt += 1) {
    const base = path.join(scratch, `install-${attempt}`);
    prefix = path.join(base, "prefix");
    mkdirSync(path.join(base, "home"), { recursive: true });
    const extra = { HOME: path.join(base, "home"), npm_config_prefix: prefix, npm_config_cache: path.join(base, "cache") };
    if (npm(options, scratch, ["install", "--global", "--no-audit", "--no-fund", `${NAME}@${version}`], extra)) break;
    // The registry's cached answers can lag behind a publish.
    const left = deadline - Date.now();
    if (left <= 0) throw new Failure(`npm install ${NAME}@${version} failed`);
    await sleep(Math.min(15_000, left));
  }
  const env = { PATH: `${path.dirname(process.execPath)}:/usr/bin:/bin`, HOME: scratch };
  for (const command of COMMANDS) {
    const run = spawnSync(path.join(prefix, "bin", command), ["--version"], { env, encoding: "utf8", timeout: 60_000 });
    if (run.status !== 0 || run.stdout !== `${version}\n`) {
      throw new Failure(`the installed ${command} --version printed ${JSON.stringify(run.stdout)} (exit ${run.status}): ${run.stderr}`);
    }
    console.log(`ok: the installed ${command} --version prints ${version}`);
  }
}

// --- main ------------------------------------------------------------------------------

if (process.argv.slice(2).some((arg) => arg === "-h" || arg === "--help")) {
  process.stdout.write(USAGE);
} else {
  const scratch = mkdtempSync(path.join(tmpdir(), "airs-npm-publish-"));
  try {
    const options = parseArguments(process.argv.slice(2));
    await { check, publish, install }[options.command](options, scratch);
  } catch (error) {
    console.error(`npm-publish: ${error.message}`);
    if (error instanceof UsageError) process.stderr.write(USAGE);
    process.exitCode = error instanceof UsageError ? 2 : 1;
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

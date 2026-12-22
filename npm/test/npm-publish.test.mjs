// scripts/npm-publish.mjs against a loopback registry (tests/npm_package.rs runs this;
// by hand: node --test npm/test/npm-publish.test.mjs). Stub release archives go through
// scripts/npm-package.sh, and the real npm publishes and installs them. Nothing leaves
// 127.0.0.1: npm gets a private configuration, cache and home.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { chmodSync, cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import path from "node:path";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const NAME = "@cdot65/prisma-airs-cli";
const PLATFORMS = ["darwin-arm64", "linux-x64", "linux-arm64"];
const TARGETS = ["aarch64-apple-darwin", "x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl"];
const TOKEN = "loopback-token";
const scratch = mkdtempSync(path.join(tmpdir(), "airs-npm-publish-test-"));
after(() => rmSync(scratch, { recursive: true, force: true }));

const nodeDir = path.dirname(process.execPath);
const baseEnv = {
  PATH: `${nodeDir}:/usr/bin:/bin`,
  HOME: path.join(scratch, "home"),
  TMPDIR: scratch,
  npm_config_cache: path.join(scratch, "cache"),
  npm_config_globalconfig: path.join(scratch, "npmrc-global"),
  npm_config_fetch_retries: "0",
};
mkdirSync(baseEnv.HOME);
writeFileSync(baseEnv.npm_config_globalconfig, "");

/** Runs a script without blocking this process, which also serves the registry. */
function run(command, args, env = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { env: { ...baseEnv, ...env }, stdio: ["ignore", "pipe", "pipe"] });
    const out = { stdout: "", stderr: "" };
    child.stdout.on("data", (chunk) => (out.stdout += chunk));
    child.stderr.on("data", (chunk) => (out.stderr += chunk));
    child.on("error", reject);
    child.on("close", (code) => resolve({ code, ...out }));
  });
}

/** Release archives of stubs that print the version, in the layout of package-release.sh. */
function releaseArchives(version, { mark = "", license } = {}) {
  const dist = mkdtempSync(path.join(scratch, "dist-"));
  let sums = "";
  for (const target of TARGETS) {
    const tree = mkdtempSync(path.join(scratch, "tree-"));
    writeFileSync(path.join(tree, "airs"), `#!/bin/sh\necho ${version}\n# ${target} ${mark}\n`);
    chmodSync(path.join(tree, "airs"), 0o755);
    for (const link of ["airs-cli", "airs-cli-rs", "scm"]) symlinkSync("airs", path.join(tree, link));
    for (const text of ["README.md", "LICENSE", "NOTICE"]) cpSync(path.join(ROOT, text), path.join(tree, text));
    if (license) {
      rmSync(path.join(tree, "LICENSE"));
      symlinkSync(license, path.join(tree, "LICENSE"));
    }
    const file = `airs-cli-${version}-${target}.tar.gz`;
    const entries = ["airs", "airs-cli", "airs-cli-rs", "scm", "README.md", "LICENSE", "NOTICE"];
    execFileSync("tar", ["-czf", path.join(dist, file), "-C", tree, ...entries]);
    sums += `${createHash("sha256").update(readFileSync(path.join(dist, file))).digest("hex")}  ${file}\n`;
  }
  writeFileSync(path.join(dist, "SHA256SUMS"), sums);
  return dist;
}

async function stage(version, options) {
  const output = path.join(mkdtempSync(path.join(scratch, "npm-")), "staged");
  const args = [path.join(ROOT, "scripts/npm-package.sh"), "--dist", releaseArchives(version, options), "--output", output, version];
  return { output, ...(await run("bash", args)) };
}

const staged = new Map();
/** The staged packages of a version, built once. */
async function packages(version) {
  if (!staged.has(version)) {
    const result = await stage(version);
    assert.equal(result.code, 0, result.stderr);
    staged.set(version, result.output);
  }
  return staged.get(version);
}

/**
 * A registry with npm's publish, dist-tag, install and OIDC exchange routes. `writes`
 * records what changed, in order; `onPublish(version)` can answer in its place, and
 * `tagStatus` is the answer to a dist-tag change.
 */
async function registry(t, { latest = "1.0.0", next = latest } = {}) {
  const state = { writes: [], exchanges: 0, tagStatus: 201, tarballs: new Map() };
  state.packument = { name: NAME, "dist-tags": { latest, next }, versions: { [latest]: { name: NAME, version: latest, dist: { integrity: "sha512-old" } } } };
  const server = createServer(async (request, response) => {
    const chunks = [];
    for await (const chunk of request) chunks.push(chunk);
    const body = Buffer.concat(chunks);
    const url = decodeURIComponent(request.url.split("?")[0]);
    const send = (status, value) => {
      response.writeHead(status, { "content-type": "application/json" });
      response.end(JSON.stringify(value));
    };
    if (url === "/github-id-token") {
      assert.equal(request.headers.authorization, "Bearer request-token");
      const claims = Buffer.from('{"repository_visibility":"private"}').toString("base64url");
      return send(200, { value: `e30.${claims}.x` });
    }
    if (url === `/-/npm/v1/oidc/token/exchange/package/${NAME}`) {
      state.exchanges += 1;
      return send(201, { token: TOKEN });
    }
    if (request.method === "GET" && url === `/${NAME}`) return send(200, state.packument);
    if (request.method === "GET" && state.tarballs.has(url)) return response.end(state.tarballs.get(url));
    if (request.method === "GET" && url === `/-/package/${NAME}/dist-tags`) return send(200, state.packument["dist-tags"]);
    if (request.method !== "PUT") return send(404, {});
    if (request.headers.authorization !== `Bearer ${TOKEN}`) return send(401, {});
    const tags = `/-/package/${NAME}/dist-tags/`;
    if (url.startsWith(tags)) {
      if (state.tagStatus !== 201) return send(state.tagStatus, { error: "refused" });
      state.packument["dist-tags"][url.slice(tags.length)] = JSON.parse(body);
      state.writes.push(`${url.slice(tags.length)} -> ${JSON.parse(body)}`);
      return send(201, {});
    }
    const upload = JSON.parse(body);
    const [version] = Object.keys(upload.versions);
    const accept = () => {
      const bytes = Buffer.from(Object.values(upload._attachments)[0].data, "base64");
      const file = `/tarballs/${version}.tgz`;
      state.tarballs.set(file, bytes);
      const manifest = upload.versions[version];
      manifest.dist.integrity = `sha512-${createHash("sha512").update(bytes).digest("base64")}`;
      manifest.dist.tarball = `${state.url}${file.slice(1)}`;
      state.packument.versions[version] = manifest;
      Object.assign(state.packument["dist-tags"], upload["dist-tags"]);
      state.writes.push(`${version} as ${Object.keys(upload["dist-tags"])}`);
    };
    const status = state.onPublish?.(version, accept);
    if (status) return send(status, { error: "refused" });
    accept();
    return send(201, {});
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  t.after(() => server.close());
  state.url = `http://127.0.0.1:${server.address().port}/`;
  const directory = mkdtempSync(path.join(scratch, "registry-"));
  const npmrc = path.join(directory, "npmrc");
  writeFileSync(npmrc, `//127.0.0.1:${server.address().port}/:_authToken=${TOKEN}\n`);
  state.run = (command, version, args = [], env = { npm_config_userconfig: npmrc }) => {
    const manifest = path.join(directory, "Cargo.toml");
    writeFileSync(manifest, `[workspace.package]\nversion = "0.0.1"\n\n[package]\nname = "airs-cli"\nversion = "${version}"\n`);
    const script = path.join(ROOT, "scripts/npm-publish.mjs");
    return run(process.execPath, [script, command, "--registry", state.url, "--manifest", manifest, "--wait", "1", ...args], env);
  };
  state.publish = async (version, args = [], env) => state.run("publish", version, ["--staged", await packages(version), ...args, `v${version}`], env);
  return state;
}

const published = (version, tag) => [...PLATFORMS.map((platform) => `${version}-${platform} as platform`), `${version} as ${tag}`];

test("a stable release: platforms first, the launcher as latest, then next; a rerun changes nothing", async (t) => {
  const npm = await registry(t);
  const first = await npm.publish("2.0.0");
  assert.equal(first.code, 0, first.stderr);
  const writes = [...published("2.0.0", "latest"), "next -> 2.0.0"];
  assert.deepEqual(npm.writes, writes);
  const again = await npm.publish("2.0.0");
  assert.equal(again.code, 0, again.stderr);
  assert.equal(again.stdout.match(/^skip: /gm).length, 4);
  assert.deepEqual(npm.writes, writes);
  const installed = await npm.run("install", "2.0.0", ["v2.0.0"]);
  assert.equal(installed.code, 0, installed.stderr);
  for (const command of ["airs", "airs-cli", "scm"]) {
    assert.ok(installed.stdout.includes(`ok: the installed ${command} --version prints 2.0.0\n`), installed.stdout);
  }
});

test("a pre-release goes to next and never to latest", async (t) => {
  const npm = await registry(t);
  const result = await npm.publish("2.0.0-rc.2");
  assert.equal(result.code, 0, result.stderr);
  assert.deepEqual(npm.writes, published("2.0.0-rc.2", "next"));
  assert.equal(npm.packument["dist-tags"].latest, "1.0.0");
  const older = await npm.run("check", "2.0.0-rc.1", ["v2.0.0-rc.1"]);
  assert.equal(older.code, 1);
  assert.match(older.stderr, /2\.0\.0-rc\.1 is older than the published next, 2\.0\.0-rc\.2/);
});

test("a dry run publishes nothing", async (t) => {
  const npm = await registry(t);
  const result = await npm.publish("2.0.0", ["--dry-run"], {});
  assert.equal(result.code, 0, result.stderr);
  assert.equal(result.stdout.match(/^would publish: /gm).length, 4);
  assert.deepEqual(npm.writes, []);
});

test("a rerun continues after a failure between two publishes", async (t) => {
  const npm = await registry(t);
  npm.onPublish = (version) => (version.endsWith("linux-arm64") ? 403 : 0);
  const failed = await npm.publish("2.0.0");
  assert.equal(failed.code, 1);
  assert.match(failed.stderr, /npm publish failed for @cdot65\/prisma-airs-cli@2\.0\.0-linux-arm64/);
  assert.deepEqual(npm.writes, published("2.0.0", "latest").slice(0, 2));
  assert.equal(npm.packument["dist-tags"].latest, "1.0.0");
  npm.onPublish = undefined;
  const rerun = await npm.publish("2.0.0");
  assert.equal(rerun.code, 0, rerun.stderr);
  assert.equal(rerun.stdout.match(/^skip: /gm).length, 2);
  assert.deepEqual(npm.writes, [...published("2.0.0", "latest"), "next -> 2.0.0"]);
});

test("an upload the registry accepted although npm failed counts as published", async (t) => {
  const npm = await registry(t);
  npm.onPublish = (version, accept) => {
    if (!version.endsWith("linux-x64")) return 0;
    accept();
    return 400;
  };
  const result = await npm.publish("2.0.0");
  assert.equal(result.code, 0, result.stderr);
  assert.match(result.stdout, /2\.0\.0-linux-x64 although npm publish failed/);
});

test("the launcher waits for platform versions the registry does not show", async (t) => {
  const npm = await registry(t);
  npm.onPublish = (version) => (version.endsWith("darwin-arm64") ? 202 : 0);
  const result = await npm.publish("2.0.0");
  assert.equal(result.code, 1);
  assert.match(result.stderr, /the launcher was not published/);
  assert.equal(npm.packument.versions["2.0.0"], undefined);
});

test("a published version with another integrity stops the run before any publish", async (t) => {
  const npm = await registry(t);
  npm.packument.versions["2.0.0"] = { name: NAME, version: "2.0.0", dist: { integrity: "sha512-other" } };
  const result = await npm.publish("2.0.0");
  assert.equal(result.code, 1);
  assert.match(result.stderr, /2\.0\.0 is already published with other contents/);
  assert.deepEqual(npm.writes, []);
});

test("next: a refused move is a warning, and a newer pre-release stays", async (t) => {
  const refused = await registry(t);
  refused.tagStatus = 403;
  const warned = await refused.publish("2.0.0");
  assert.equal(warned.code, 0, warned.stderr);
  assert.match(warned.stdout, /^warning: next still names 1\.0\.0: move it by hand/m);
  const newer = await registry(t, { next: "3.0.0-rc.1" });
  const kept = await newer.publish("2.0.0");
  assert.equal(kept.code, 0, kept.stderr);
  assert.deepEqual(newer.writes, published("2.0.0", "latest"));
});

test("trusted publishing: npm exchanges the GitHub identity, with no token configured", async (t) => {
  const [major, minor] = execFileSync(path.join(nodeDir, "npm"), ["--version"], { env: baseEnv, encoding: "utf8" }).split(".").map(Number);
  if (major < 11 || (major === 11 && minor < 21) || (major === 12 && minor < 2)) {
    return t.skip(`npm ${major}.${minor} has no dist-tag support for trusted publishing`);
  }
  const npm = await registry(t);
  const refused = await npm.publish("2.0.0", [], {});
  assert.equal(refused.code, 1);
  assert.match(refused.stderr, /ENEEDAUTH/);
  const env = { GITHUB_ACTIONS: "true", ACTIONS_ID_TOKEN_REQUEST_URL: `${npm.url}github-id-token`, ACTIONS_ID_TOKEN_REQUEST_TOKEN: "request-token" };
  const result = await npm.publish("2.0.0", [], env);
  assert.equal(result.code, 0, result.stderr);
  assert.equal(npm.exchanges, 5);
  assert.deepEqual(npm.writes, [...published("2.0.0", "latest"), "next -> 2.0.0"]);
});

test("bad tags, versions and arguments are refused before the registry is changed", async (t) => {
  const npm = await registry(t, { latest: "2.0.0-rc.10" });
  for (const tag of ["2.0.0", "v2.0", "v02.0.0", "v2.0.0+build", "v2.0.0-01", "v2.0.0;id", "v2.0.0\n", "v$(id)", "v../2.0.0"]) {
    const result = await npm.run("check", "2.0.0", [tag]);
    assert.equal(result.code, 1, tag);
    assert.match(result.stderr, /is not v<semver>/, tag);
  }
  for (const [version, args, message] of [
    ["2.0.1", ["v2.0.0"], /does not name the version in Cargo\.toml, "2\.0\.1"/],
    ["2.0.0-rc.9", ["v2.0.0-rc.9"], /2\.0\.0-rc\.9 is older than the published latest, 2\.0\.0-rc\.10/],
    ["1.9.9", ["v1.9.9"], /1\.9\.9 is older than the published latest/],
    ["2.0.0", ["--prerelease", "true", "v2.0.0"], /2\.0\.0 is not a pre-release, but the GitHub release says otherwise/],
  ]) {
    const result = await npm.run("check", version, args);
    assert.equal(result.code, 1, result.stdout);
    assert.match(result.stderr, message);
  }
  const accepted = await npm.run("check", "2.0.0", ["--prerelease", "false", "v2.0.0"]);
  assert.equal(accepted.code, 0, accepted.stderr);
  for (const args of [["--tag", "v2.0.0"], ["v2.0.0", "v2.0.0"], ["--prerelease", "maybe", "v2.0.0"], ["--dry-run", "v2.0.0"], ["-v2.0.0"]]) {
    const result = await npm.run("check", "2.0.0", args);
    assert.equal(result.code, 2, args.join(" "));
    assert.match(result.stderr, /scripts\/npm-publish\.mjs check/);
  }
});

test("staging refuses an archive whose LICENSE links to a file of this machine", async () => {
  const result = await stage("2.0.0", { license: "/proc/self/environ" });
  assert.equal(result.code, 1);
  assert.match(result.stderr, /LICENSE is not a regular file/);
});

#!/usr/bin/env node
// Validate and locally load sealed plugin bundles in disposable native harness homes.
// Usage: node scripts/release-native.mjs --artifacts DIR --out NEW_DIR [--execute]
//        [--codex BINARY] [--claude BINARY] [--agy BINARY] [--qwen BINARY_OR_CLI_JS]
//        [--kimi PATH_TO_VALIDATE_PLUGIN_PY]
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { execFile, spawn } from "node:child_process";
import { createServer } from "node:http";
import { promisify } from "node:util";
import { createInterface } from "node:readline";
import { tmpdir, arch, release } from "node:os";
import { basename, dirname, join, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { parse } from "yaml";
import { verifyArtifacts, extractArtifact } from "./release-artifacts.mjs";
import { ReleaseError } from "./release-version.mjs";
import { antigravityBlock } from "./deploy.mjs";
const executeFile = promisify(execFile), here = dirname(fileURLToPath(import.meta.url));
const encode = (value) => JSON.stringify(value, null, 2) + "\n";
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
const profile = '(version 1)(allow default)(deny network*)(allow network-outbound (remote ip "localhost:*"))(allow network-inbound (local ip "localhost:*"))';
function canonical(path) {
  if (existsSync(path)) return realpathSync.native(path);
  const parent = dirname(path);
  if (parent === path) throw new ReleaseError(`path has no accessible filesystem root: ${path}`);
  return join(canonical(parent), basename(path));
}
export function isolatedEnvironment(home) {
  const env = { HOME: home, USERPROFILE: home, XDG_CONFIG_HOME: join(home, ".config"), CODEX_HOME: join(home, ".codex"), CLAUDE_CONFIG_DIR: join(home, ".claude"), DISABLE_UPDATES: "1", CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC: "1" };
  for (const key of ["PATH", "SystemRoot", "WINDIR", "COMSPEC", "PATHEXT", "TMP", "TEMP"]) if (process.env[key]) env[key] = process.env[key];
  return env;
}
function command(binary, args) {
  return process.platform === "darwin" ? { binary: "/usr/bin/sandbox-exec", args: ["-p", profile, binary, ...args] } : { binary, args };
}
export function requireNativeSuccess(result) {
  const checks = result.runs;
  if (result.status !== "pass" || checks?.length !== 3 || !checks.every((check) => check.exit === 0 && check.result?.success && !check.result.directory?.incomplete && !check.result.directory?.failure && !(check.result.directory?.findings ?? []).some((finding) => finding.blocking)) || !result.seed?.detected || !result.readmeControl?.detected) throw new ReleaseError("Claude native validation or seeded controls failed");
}
export function requireExactNames(actual, expected) {
  if (encode([...actual].sort()) !== encode([...expected].sort())) throw new ReleaseError("native skill names differ from sealed artifact, or skills load more than once");
}
async function catalog(binary, env, cwd) {
  const wrapped = command(binary, ["app-server"]), child = spawn(wrapped.binary, wrapped.args, { env, cwd, stdio: ["pipe", "pipe", "pipe"], windowsHide: true });
  const lines = createInterface({ input: child.stdout }), pending = new Map();
  let stderr = "", ended = false;
  child.stderr.on("data", (data) => { stderr = (stderr + data).slice(-32000); });
  const finish = (error) => { ended = true; for (const { reject } of pending.values()) reject(error); pending.clear(); };
  child.on("error", (error) => finish(error));
  child.stdin.on("error", (error) => finish(error));
  child.on("exit", () => finish(new ReleaseError(`Codex app-server exited: ${stderr}`)));
  lines.on("line", (line) => {
    let message;
    try { message = JSON.parse(line); }
    catch { finish(new ReleaseError("Codex app-server emitted invalid JSON")); return; }
    const request = pending.get(message.id);
    if (request) { pending.delete(message.id); if (message.error) request.reject(new ReleaseError(encode(message.error))); else request.resolve(message.result); }
  });
  const rpc = (id, method, params) => new Promise((resolve, reject) => {
    if (ended) { reject(new ReleaseError("Codex app-server is no longer running")); return; }
    const timer = setTimeout(() => { pending.delete(id); reject(new ReleaseError(`Codex ${method} timed out`)); }, 25000);
    pending.set(id, { resolve: (value) => { clearTimeout(timer); resolve(value); }, reject: (error) => { clearTimeout(timer); reject(error); } });
    child.stdin.write(JSON.stringify({ id, method, params }) + "\n");
  });
  try {
    await rpc(1, "initialize", { clientInfo: { name: "release-native", version: "1.0.0" } });
    child.stdin.write('{"method":"initialized"}\n');
    return await rpc(2, "skills/list", { cwds: [cwd], forceReload: true });
  } finally {
    lines.close();
    if (child.pid && child.exitCode === null && child.signalCode === null) {
      const exited = new Promise((resolve) => child.once("exit", resolve)); child.kill();
      const timer = setTimeout(() => child.kill("SIGKILL"), 3000);
      await exited; clearTimeout(timer);
    }
  }
}

// Kimi ships a Python validator, not a plugin-manager CLI. Registration and
// live skill loading remain separate install/upgrade checks.
export async function validateKimiPackage(validator, pack, run) {
  if (!validator || basename(validator) !== "validate_plugin.py" || !existsSync(validator)) {
    throw new ReleaseError("Kimi requires --kimi /path/to/plugin-builder/scripts/validate_plugin.py");
  }
  const script = realpathSync(validator);
  const validatorSha256 = hash(readFileSync(script));
  await run(process.platform === "win32" ? "python" : "python3", [script, pack]);
  return { nativeVersion: "validate_plugin.py@" + validatorSha256, validatorSha256, scope: "package-only" };
}

// Qwen has no catalog command, so one headless session runs against a loopback stub: its init
// event lists the slash commands and its request shows which skills the model is offered.
export async function validateQwenPackage({ pack, name, expected, files, env, run }) {
  env.QWEN_HOME = join(env.HOME, ".qwen");
  mkdirSync(env.QWEN_HOME, { recursive: true });
  writeFileSync(join(env.QWEN_HOME, "settings.json"), encode({ $version: 4, security: { auth: { selectedType: "openai" } }, general: { enableAutoUpdate: false }, privacy: { usageStatisticsEnabled: false } }));
  await run(["extensions", "install", pack, "--consent"]);
  const installed = join(env.QWEN_HOME, "extensions", name);
  for (const [file, record] of Object.entries(files)) if (!existsSync(join(installed, file)) || hash(readFileSync(join(installed, file))) !== record.sha256) throw new ReleaseError(`Qwen installed bytes differ: ${file}`);
  const requests = [];
  const stub = createServer((request, response) => {
    let body = "";
    request.on("data", (data) => { body += data; }).on("end", () => {
      requests.push(body);
      const chunk = (delta, finish_reason) => `data: ${JSON.stringify({ id: "stub", created: 1, model: "stub", object: "chat.completion.chunk", choices: [{ index: 0, delta, finish_reason }] })}\n\n`;
      response.writeHead(200, { "content-type": "text/event-stream" });
      response.end(chunk({ role: "assistant", content: "ok" }, null) + chunk({}, "stop") + "data: [DONE]\n\n");
    });
  });
  await new Promise((resolve, reject) => { stub.on("error", reject); stub.listen(0, "127.0.0.1", resolve); });
  let events;
  try {
    Object.assign(env, { OPENAI_API_KEY: "release-probe-dummy-not-a-real-key", OPENAI_MODEL: "stub", QWEN_DEBUG_LOG_FILE: "1", OPENAI_BASE_URL: `http://127.0.0.1:${stub.address().port}/v1` });
    events = (await run(["hello", "-o", "stream-json"])).split("\n").filter((line) => line.startsWith("{")).map((line) => JSON.parse(line));
  } finally { stub.closeAllConnections(); stub.close(); }
  // Qwen reports a failed hook only in its debug log; the session itself succeeds.
  const sessionStart = Boolean(JSON.parse(readFileSync(join(pack, "qwen-extension.json"), "utf8")).hooks?.SessionStart);
  if (sessionStart) {
    const debug = join(env.QWEN_HOME, "debug"), log = existsSync(debug) ? readdirSync(debug).filter((file) => file.endsWith(".txt")).map((file) => readFileSync(join(debug, file), "utf8")).join("\n") : "";
    const outcomes = [...log.matchAll(/ended for event SessionStart: (\w+)/g)].map((match) => match[1]);
    if (!outcomes.length || outcomes.some((outcome) => outcome !== "success")) throw new ReleaseError(`Qwen session-start hook did not succeed: ${outcomes.join(", ") || "never ran"}`);
  }
  const prefix = `${name}:`;
  const commands = (events.find((event) => event.subtype === "init")?.slash_commands ?? []).filter((command) => command.startsWith(prefix));
  const offered = [...new Set(requests.flatMap((body) => [...body.matchAll(/<name>(?:\\n|\s)*([^\s<\\]+)(?:\\n|\s)*<\/name>/g)].map((match) => match[1])).filter((skill) => skill.startsWith(prefix)))];
  const policy = Object.fromEntries(expected.map((skill) => [skill, parse(readFileSync(join(pack, "skills", skill, "SKILL.md"), "utf8").split(/^---\s*$/m)[1])]));
  requireExactNames(commands, expected.filter((skill) => policy[skill]["user-invocable"] !== false).map((skill) => prefix + skill));
  requireExactNames(offered, expected.filter((skill) => !policy[skill]["disable-model-invocation"]).map((skill) => prefix + skill));
  return { commands, offeredToModel: offered, invocationPoliciesMatched: true, installedFilesMatched: Object.keys(files).length, sessionStartHook: sessionStart ? "success" : "none declared", model: "loopback stub" };
}

export function nativeBinary(host, binaries) {
  if (host === "agy") {
    const reason = antigravityBlock();
    if (reason) throw new ReleaseError("Antigravity native evidence blocked: " + reason);
  }
  if (!binaries[host]) throw new ReleaseError("Unsupported native host: " + host);
  return binaries[host];
}

export async function verifyNative({ artifacts, out, execute = false, codex = "codex", claude = "claude", agy = "agy", qwen = "qwen", kimi, progress = () => {} }) {
  artifacts = realpathSync.native(resolve(artifacts)); out = canonical(resolve(out));
  const metadata = verifyArtifacts(artifacts);
  const result = { schema: 1, status: "not-run", mode: execute ? "native-evidence" : "dry-run", publishable: false, candidateSha: metadata.candidateSha, product: metadata.name, version: metadata.version, platform: { os: process.platform, release: release(), arch: arch() }, isolation: { homes: "disposable", credentials: "environment allowlist; no user configuration", network: process.platform === "darwin" ? "loopback-only sandbox" : "not-enforced" }, plan: metadata.assets.map((asset) => ({ host: asset.host, asset: asset.name, sha256: asset.sha256, binary: { codex, claude, agy, qwen, kimi: kimi ?? null }[asset.host] })), rows: [], pending: ["product", "scope", "compatibility", "upgrade", "remaining-platforms"] };
  if (!execute) return result;
  if (existsSync(out) || out === artifacts || out.startsWith(artifacts + sep)) throw new ReleaseError("native evidence needs a new directory outside sealed artifacts");
  result.started = new Date().toISOString();
  result.tooling = Object.fromEntries(["release-native.mjs", "release-artifacts.mjs", "probe-claude-validation.mjs"].map((name) => [name, hash(readFileSync(join(here, name)))]));
  mkdirSync(out, { recursive: true });
  const temporary = mkdtempSync(join(tmpdir(), "release-native-"));
  try {
    for (const asset of metadata.assets) {
      progress(`${metadata.name}/${asset.host}`);
      const pack = join(temporary, asset.host), home = join(temporary, `${asset.host}-home`), workspace = join(home, "workspace");
      extractArtifact(join(artifacts, asset.name), pack, asset.files); mkdirSync(workspace, { recursive: true });
      const env = isolatedEnvironment(home), expected = Object.keys(asset.files).filter((file) => file.endsWith("/SKILL.md")).map((file) => basename(dirname(file))).sort();
      const row = { host: asset.host, asset: asset.name, assetSha256: asset.sha256, status: "fail", expectedSkills: expected, checks: [] };
      result.rows.push(row);
      const run = async (binary, args) => {
        const wrapped = command(binary, args);
        // Native failures retain their output in the evidence before stopping.
        try {
          const output = await executeFile(wrapped.binary, wrapped.args, { env, cwd: workspace, encoding: "utf8", timeout: 30000, maxBuffer: 8 * 1024 * 1024, windowsHide: true });
          row.checks.push({ command: [binary, ...args], exit: 0, ...output }); return output.stdout;
        } catch (error) {
          row.checks.push({ command: [binary, ...args], exit: error.code, signal: error.signal, stdout: error.stdout, stderr: error.stderr });
          throw new ReleaseError(`native command failed: ${binary} ${args[0]}: ${error.message}`);
        }
      };
      if (asset.host === "kimi") {
        Object.assign(row, await validateKimiPackage(kimi, pack, run));
        row.status = "pass";
        continue;
      }
      const binary = nativeBinary(asset.host, {codex, claude, agy, qwen});
      // npm installs Qwen on Windows as a .cmd shim, which execFile cannot start; accept its cli.js.
      const launch = (args) => /\.[cm]?js$/.test(binary) ? run(process.execPath, [binary, ...args]) : run(binary, args);
      row.nativeVersion = (await launch(["--version"])).trim();
      if (asset.host === "codex") {
        mkdirSync(env.CODEX_HOME);
        const market = JSON.parse(readFileSync(join(pack, ".agents/plugins/marketplace.json"))).name;
        await run(codex, ["plugin", "marketplace", "add", pack, "--json"]);
        const installed = JSON.parse(await run(codex, ["plugin", "add", `${metadata.name}@${market}`, "--json"]));
        const cache = realpathSync.native(installed.installedPath);
        if (!cache.startsWith(realpathSync.native(home) + sep)) throw new ReleaseError("Codex install escaped the disposable home");
        for (const [file, record] of Object.entries(asset.files)) if (hash(readFileSync(join(cache, file))) !== record.sha256) throw new ReleaseError(`Codex installed bytes differ: ${file}`);
        const response = await catalog(codex, env, workspace);
        const errors = response.data.flatMap((group) => group.errors);
        if (errors.length) throw new ReleaseError(`Codex skill catalog errors: ${encode(errors)}`);
        const loaded = response.data.flatMap((group) => group.skills).filter((skill) => realpathSync.native(skill.path).startsWith(cache + sep));
        requireExactNames(loaded.map((skill) => basename(dirname(skill.path))), expected);
        row.catalog = { skills: loaded.map((skill) => ({ name: skill.name, path: skill.path })), errors, installedFilesMatched: Object.keys(asset.files).length };
      } else if (asset.host === "claude") {
        const probe = JSON.parse(await run(process.execPath, [join(here, "probe-claude-validation.mjs"), "--pack", pack, "--snapshot", "--binary", claude]));
        requireNativeSuccess(probe); requireExactNames(probe.hashes.map((skill) => skill.name), expected);
        row.seededProbe = probe;
        const details = await run(claude, ["--plugin-dir", pack, "plugin", "details", metadata.name]);
        if (Number(/Skills \((\d+)\)/.exec(details)?.[1]) !== expected.length) throw new ReleaseError("Claude inline discovery count differs from artifact");
      } else if (asset.host === "qwen") {
        row.catalog = await validateQwenPackage({ pack, name: metadata.name, expected, files: asset.files, env, run: launch });
      } else {
        const validation = JSON.parse(await run(agy, ["plugin", "validate", pack, "--strict", "--json"]));
        if (validation.components?.skills !== expected.length || validation.findings?.length) throw new ReleaseError("agy native validation failed or omitted skills");
        await run(agy, ["plugin", "install", pack]);
        mkdirSync(join(home, ".gemini/antigravity-cli"), { recursive: true });
        writeFileSync(join(home, ".gemini/antigravity-cli/settings.json"), '{"modelProvider":"gemini"}\n');
        env.GEMINI_API_KEY = "release-probe-dummy-not-a-real-key"; env.GOOGLE_GEMINI_BASE_URL = "http://127.0.0.1:9";
        const listing = JSON.parse(await run(agy, ["--output-format", "json", "--print", "/skills"]));
        if (listing.num_turns !== 0) throw new ReleaseError("agy catalog unexpectedly used a model turn");
        const loaded = listing.command.data.skills.filter((skill) => skill.plugin === metadata.name);
        requireExactNames(loaded.map((skill) => skill.name), expected.map((name) => `${metadata.name}:${name}`));
        for (const name of expected) {
          const text = readFileSync(join(pack, "skills", name, "SKILL.md"), "utf8"), fields = parse(text.split(/^---\s*$/m)[1]);
          if (loaded.find((skill) => skill.name === `${metadata.name}:${name}`).model_invocable !== !fields["disable-model-invocation"]) throw new ReleaseError(`agy invocation policy differs: ${name}`);
        }
        const cache = realpathSync.native(dirname(dirname(dirname(loaded[0].path))));
        if (!cache.startsWith(realpathSync.native(home) + sep)) throw new ReleaseError("agy install escaped the disposable home");
        for (const [file, record] of Object.entries(asset.files)) if (hash(readFileSync(join(cache, file))) !== record.sha256) throw new ReleaseError(`agy installed bytes differ: ${file}`);
        row.catalog = { skills: loaded, numTurns: listing.num_turns, invocationPoliciesMatched: true, installedFilesMatched: Object.keys(asset.files).length };
      }
      row.status = "pass";
      writeFileSync(join(out, "native-evidence.json"), encode(result));
    }
    result.status = "pass";
  } catch (error) {
    result.status = "fail"; result.errors = [error.message];
  } finally {
    result.finished = new Date().toISOString();
    try { writeFileSync(join(out, "native-evidence.json"), encode(result)); }
    // Codex on Windows can hold its home open briefly after exiting.
    finally { rmSync(temporary, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 }); }
  }
  return result;
}

if (import.meta.main ?? (process.argv[1] && existsSync(process.argv[1]) && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url))) {
  try {
    const args = process.argv.slice(2), options = {};
    while (args.length) {
      const key = args.shift();
      if (key === "--execute") options.execute = true;
      else if (["--artifacts", "--out", "--codex", "--claude", "--agy", "--qwen", "--kimi"].includes(key) && args.length) options[key.slice(2)] = args.shift();
      else throw new ReleaseError(`unknown/incomplete option: ${key}`);
    }
    if (!options.artifacts || !options.out) throw new ReleaseError("usage: --artifacts DIR --out NEW_DIR [--execute] [--HOST BINARY]");
    options.progress = (phase) => console.error(`native: ${phase}`);
    const result = await verifyNative(options); console.log(encode(result)); process.exitCode = result.status === "fail" ? 1 : 0;
  } catch (error) { const expected = error instanceof ReleaseError; console.error(encode({ status: expected ? "fail" : "error", errors: [error.message] })); process.exitCode = expected ? 1 : 2; }
}

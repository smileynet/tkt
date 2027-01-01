#!/usr/bin/env node
// deploy.mjs 1.13.5 (grey-matter) — deploy a skill pack to every agent harness on this machine.
//
// One deployer for every project that ships skills (proposal 08). The project declares WHAT
// it ships in .claude-plugin/plugin.json (name, version, `skills` dirs; deploy-only settings
// under `metadata.deploy`). This file owns WHERE and HOW: the harness table below, copy or
// link into skill roots, self-contained shared resources, ownership manifests, plugin packaging, and the rule that
// no harness sees a skill twice. Other projects vendor this file at tools/deploy.mjs; it is
// dependency-free and finds its pack as the parent of its own directory (or --pack DIR).
//
// Usage:
//   node deploy.mjs [install] [--dry-run] [--force] [--link] [--allow-dual] [--no-agy] [--no-kirocrew]
//                   [--no-dsh] [--no-qwen] [--project] [--root DIR]... [--pack DIR] [--portfolio FILE]
//   node deploy.mjs list | uninstall [--dry-run] [--root DIR]...
//   node deploy.mjs check [--static | --profile directory] # --static omits native validators
//   node deploy.mjs audit [--strict] [--json] [--portfolio FILE] # unowned dirs, shared names, skills a harness sees twice
//   node deploy.mjs agy [build|install] [--out DIR]
//   node deploy.mjs kirocrew [build|install] [--out DIR]
//   node deploy.mjs dsh [build|install] [--out DIR] [--profile NAME]...
//   node deploy.mjs qwen [build|install] [--out DIR]
//
// Install with no --root picks roots from the harness table: of the harnesses present here
// (their home dir exists), each one sees each skill exactly once, counting a plugin of this
// pack as its copy, and roots a harness is only *claimed* to read never count as its copy.
// Copies this pack left in roots it no longer needs are removed (manifest-tracked only). It
// also packages the agy plugin when ~/.gemini exists, and the Kiro Crew app when ~/.kiro/crew does. With --root, it installs exactly
// there, except a root read by a harness that has this pack's plugin (--allow-dual overrides).
// ~/.config/grey-matter/harnesses.json {"notInUse": ["kirocrew"]} makes --no-kirocrew (or agy,
// dsh, qwen) permanent for this user.
//
// Safety: only manifest-tracked dirs are ever removed or overwritten; a foreign dir with the
// same name is refused unless --force. Codex refresh requires its CLI and a local marketplace.

import {
  cpSync, existsSync, lstatSync, mkdirSync, mkdtempSync, renameSync, unlinkSync, readdirSync, readFileSync, readlinkSync, realpathSync, rmSync, statSync,
  symlinkSync, writeFileSync,
} from "node:fs";
import { createHash } from "node:crypto";
import { execFileSync, spawnSync } from "node:child_process";
import { homedir, platform } from "node:os";
import { basename, dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const DEPLOY_VERSION = "1.18.0";
export class PackError extends Error {}
const HOME = homedir();

// Bind the owner's classification to an OS installation. A synced home, a
// hostname or the presence of another Google product cannot opt a machine in.
export function machineBinding() {
  const run = (exe, args) => execFileSync(exe, args, {
    encoding: "utf8", windowsHide: true, timeout: 5000, stdio: ["ignore", "pipe", "ignore"],
  });
  let id;
  if (platform() === "win32") {
    id = run(join(process.env.SystemRoot || "C:/Windows", "System32/reg.exe"),
      ["query", "HKLM\\SOFTWARE\\Microsoft\\Cryptography", "/v", "MachineGuid", "/reg:64"])
      .match(/MachineGuid\s+REG_SZ\s+([\da-f-]+)/i)?.[1];
  } else if (platform() === "darwin") {
    id = run("/usr/sbin/ioreg", ["-rd1", "-c", "IOPlatformExpertDevice"])
      .match(/"IOPlatformUUID"\s*=\s*"([\da-f-]+)"/i)?.[1];
  } else if (platform() === "linux") {
    id = readFileSync("/etc/machine-id", "utf8").trim();
  }
  const value = id?.replaceAll("-", "").toLowerCase();
  if (!value || !/^[0-9a-f]{32}$/.test(value) || /^0+$/.test(value)) throw new PackError("machine identity unavailable");
  return createHash("sha256").update("grey-matter:antigravity:" + value).digest("hex");
}

export function antigravityBlock(home = HOME) {
  const dir = join(home, ".config", "grey-matter");
  try {
    if (lstatSync(join(dir, "antigravity.work"), { throwIfNoEntry: false })) return "work machine";
    const path = join(dir, "antigravity.json");
    if (!lstatSync(path, { throwIfNoEntry: false })?.isFile()) return "missing machine policy";
    const policy = JSON.parse(readFileSync(path, "utf8"));
    if (policy?.classification === "work") return "work machine";
    if (policy?.classification !== "personal" || !policy.binding ||
        Object.keys(policy).some(k => !["classification", "binding"].includes(k))) return "invalid or unbound machine policy";
    if (policy.binding !== machineBinding()) return "machine binding mismatch";
    return null;
  } catch {
    return "unreadable machine policy or identity";
  }
}
const isDir = (p) => { try { return statSync(p).isDirectory(); } catch { return false; } };
const isFile = (p) => { try { return statSync(p).isFile(); } catch { return false; } };
const exists = (p) => { try { lstatSync(p); return true; } catch { return false; } };
const readJson = (p) => { try { return JSON.parse(readFileSync(p, "utf8")); } catch { return null; } };
// Roots are compared by where they really are: one harness's root can be a symlink to
// another's (~/.codex/skills -> ~/.kiro/skills), and then both harnesses share every copy.
const real = (p) => { try { return realpathSync(p); } catch { return resolve(p); } };
const uniqReal = (roots) => roots.filter((r, i) => roots.findIndex((q) => real(q) === real(r)) === i);
const tilde = (p) => (p.startsWith(HOME + sep) ? "~" + p.slice(HOME.length) : p);

// --- The pack ----------------------------------------------------------------------------
export function loadPack(dir) {
  const manifestPath = join(dir, ".claude-plugin", "plugin.json");
  const manifest = readJson(manifestPath);
  if (!manifest?.name) throw new PackError(`no pack manifest (name) at ${manifestPath}`);
  const listed = [].concat(manifest.skills ?? []);
  const dirs = [...new Set(["./skills", ...listed].map((p) => resolve(dir, p)))];
  const skills = [];
  for (const d of dirs) {
    if (isFile(join(d, "SKILL.md"))) { skills.push({ name: basename(d), src: d }); continue; }
    if (!isDir(d)) continue;
    for (const n of readdirSync(d).sort()) {
      if (isFile(join(d, n, "SKILL.md"))) skills.push({ name: n, src: join(d, n) });
    }
  }
  const deploy = manifest.metadata?.deploy ?? {};
  return { dir, manifest, manifestPath, name: manifest.name, version: manifest.version, listed, dirs, skills, deploy };
}

function frontmatterName(skillMd) {
  const m = readFileSync(skillMd, "utf8").match(/^---\s*[\r\n]([\s\S]*?)[\r\n]---/);
  const line = m?.[1].split(/\r?\n/).find((l) => /^name\s*:/.test(l));
  return line ? line.replace(/^name\s*:\s*/, "").trim().replace(/^["']|["']$/g, "") : null;
}

// name == dir, names unique once flattened, and no reference to a skill outside the pack
// (metadata.deploy.forbidRefs: a pack that must work on its own lists its neighbours here).
function legalFiles(pack) {
  const files = [...(pack.deploy.legalFiles ?? [])];
  for (const skill of pack.skills) {
    for (const name of pack.deploy.skillLicenseFiles ?? []) files.push(relative(pack.dir, join(skill.src, name)));
  }
  return files;
}

export function lint(pack) {
  const errors = [];
  for (const file of legalFiles(pack)) {
    const path = resolve(pack.dir, file);
    if (!real(path).startsWith(real(pack.dir) + sep) || !isFile(path) || !readFileSync(path, "utf8").trim()) {
      errors.push(`required legal artifact missing, empty or outside pack: ${file}`);
    }
  }
  const seen = new Map();
  const forbid = (pack.deploy.forbidRefs ?? []).map((r) => new RegExp(`\\b${r.replace(/[-/\\^$*+?.()|[\]{}]/g, "\\$&")}\\b`));
  for (const s of pack.skills) {
    const rel = relative(pack.dir, s.src);
    const fm = frontmatterName(join(s.src, "SKILL.md"));
    if (fm && fm !== s.name) errors.push(`name mismatch: ${rel}/SKILL.md declares "${fm}" but its folder is "${s.name}"`);
    if (seen.has(s.name)) errors.push(`duplicate skill name "${s.name}": ${seen.get(s.name)} and ${rel} (names must be unique once flattened)`);
    else seen.set(s.name, rel);
    const text = readFileSync(join(s.src, "SKILL.md"), "utf8");
    const hits = forbid.filter((re) => re.test(text)).map((re) => re.source.replace(/\\b|\\/g, ""));
    if (hits.length) errors.push(`${rel}/SKILL.md references skills outside the pack: ${hits.join(", ")}`);
  }
  return errors;
}

// --- Harnesses ---------------------------------------------------------------------------
// `own`: the root the deployer copies into for this harness. `reads`: every user-level root
// it scans; `claimed: true` marks one we have not seen it load (it counts against duplicates,
// never as the harness's copy). `project`: project-level dir names it scans (<proj>/<d>/skills).
// `plugin`: how to tell whether this pack is installed as the harness's plugin.
const CODEX_HOME = () => process.env.CODEX_HOME || join(HOME, ".codex");
const ZCODE_HOME = () => process.env.ZCODE_HOME || join(HOME, ".zcode");
const KIMI_CODE_HOME = () => process.env.KIMI_CODE_HOME || join(HOME, ".kimi-code");
const DSH_HOME = () => process.env.DSH_HOME || join(HOME, ".dsh");
const QWEN_HOME = () => process.env.QWEN_HOME || join(HOME, ".qwen");
const SHARED = () => join(HOME, ".agents", "skills");
const HARNESSES = () => [
  { id: "kiro", home: join(HOME, ".kiro"), own: join(HOME, ".kiro", "skills"),
    reads: [{ root: join(HOME, ".kiro", "skills") }], project: [".kiro"] },
  { id: "codex", home: CODEX_HOME(), own: join(CODEX_HOME(), "skills"),
    reads: [{ root: join(CODEX_HOME(), "skills") }, { root: SHARED() }],
    project: [".codex", ".agents"], plugin: codexPlugin },
  { id: "claude", home: join(HOME, ".claude"), own: join(HOME, ".claude", "skills"),
    reads: [{ root: join(HOME, ".claude", "skills") }], project: [".claude", ".agents"], plugin: claudePlugin },
  { id: "opencode", home: join(HOME, ".config", "opencode"), own: join(HOME, ".config", "opencode", "skills"),
    reads: [{ root: join(HOME, ".config", "opencode", "skills") }, { root: join(HOME, ".claude", "skills") }, { root: SHARED() }],
    project: [".opencode", ".claude", ".agents"] },
  { id: "zcode", home: ZCODE_HOME(), own: join(ZCODE_HOME(), "skills"),
    reads: [{ root: join(ZCODE_HOME(), "skills") }, { root: SHARED() }],
    project: [".zcode", ".agents"], plugin: zcodePlugin },
  { id: "kimi-code", home: KIMI_CODE_HOME(), own: join(KIMI_CODE_HOME(), "skills"),
    reads: [{ root: join(KIMI_CODE_HOME(), "skills") }, { root: SHARED() }],
    project: [".kimi-code", ".agents"] },
  { id: "dsh", home: DSH_HOME(), own: join(DSH_HOME(), "skills"),
    reads: [{ root: join(DSH_HOME(), "skills") }, { root: SHARED() }],
    project: [".dsh", ".agents"], plugin: dshPlugin },
  { id: "qwen", home: QWEN_HOME(), own: join(QWEN_HOME(), "skills"),
    reads: [{ root: join(QWEN_HOME(), "skills") }, { root: SHARED() }],
    project: [".qwen", ".agents"], plugin: qwenPlugin },
];

// Apps this run left on an older copy, printed after every pack is installed. The run still
// exits 0: the other apps are current, and what is left needs the owner, not a failed deploy.
const leftBehind = [];
const rerun = () => ["node", ...process.argv.slice(1)].map((a) => (/\s/.test(a) ? `"${a}"` : a)).join(" ");
function printLeftBehind() {
  if (!leftBehind.length) return;
  console.log("\nstill on an older copy:");
  for (const { app, reason, finish } of leftBehind) console.log(`  ${app}: ${reason}\n    ${finish}`);
}

// Claude Code: installed_plugins.json lists `<name>@<marketplace>` ids with their install path.
const claudeCoverage = new Map();
function claudePlugin(pack) {
  if (claudeCoverage.has(pack.name)) return claudeCoverage.get(pack.name);
  const dir = process.env.CLAUDE_CODE_PLUGIN_CACHE_DIR || join(HOME, ".claude", "plugins");
  const data = readJson(join(dir, "installed_plugins.json"));
  const id = Object.keys(data?.plugins ?? {}).find((k) => k.startsWith(`${pack.name}@`));
  return id ? `Claude plugin ${id}` : null;
}

function claudeInventory() {
  const result = spawnSync("claude", ["plugin", "list", "--json"], { encoding: "utf8" });
  if (result.error || result.status !== 0) throw new PackError(`Claude installed inventory unavailable: ${result.error?.message ?? result.stderr}`);
  const rows = JSON.parse(result.stdout);
  if (!Array.isArray(rows) || rows.some((row) => typeof row?.id !== "string" || typeof row.enabled !== "boolean")) throw new PackError("invalid Claude installed inventory");
  return rows;
}

function verifyClaudeSource(pack, args) {
  if (!claudePlugin(pack)) return;
  if (args.dryRun) { console.log(`\nwould verify Claude plugin ${pack.name} active source`); return; }
  const rows = claudeInventory().filter((row) => row.enabled && row.id.startsWith(`${pack.name}@`));
  if (!rows.length) { claudeCoverage.set(pack.name, null); return; }
  if (rows.length !== 1 || typeof rows[0].readFromFolder !== "string" || !isDir(rows[0].readFromFolder) || real(rows[0].readFromFolder) !== real(pack.dir) || rows[0].folderVersion !== pack.version) {
    throw new PackError(`${pack.name}: Claude must report this checkout/version through readFromFolder before deploy; update Claude and register this local marketplace`);
  }
  claudeCoverage.set(pack.name, `Claude plugin ${rows[0].id}`);
  console.log(`\nverified Claude plugin ${rows[0].id}: reads ${pack.dir} directly; reload or start a new session`);
}

// Codex: enabled marketplace plugins are `[plugins."<name>@<marketplace>"] enabled = true`.
function codexPlugin(pack) {
  const config = join(CODEX_HOME(), "config.toml");
  if (!isFile(config)) return null;
  for (const section of readFileSync(config, "utf8").split(/(?=^\[)/m)) {
    const id = /^\[plugins\.["']([^"']+)["']\]/.exec(section)?.[1];
    if (id?.startsWith(`${pack.name}@`) && /^enabled\s*=\s*true\s*(?:#.*)?$/m.test(section)) return `Codex plugin ${id}`;
  }
  return null;
}

// ZCode: `~/.zcode/cli/config.json` records `plugins.enabledPlugins["<name>@<marketplace>"]`
// booleans. Only an explicit true is coverage: a foreign install record with no entry lists
// [disabled] on ZCode 0.17.1 until `plugins enable` writes one (Windows trial 2026-11-08), so
// a bare cache hit proves nothing — ask the CLI for its verdict when reachable, else treat the
// harness as uncovered and deploy keeps the bare copies carrying the pack.
const zcodeCoverage = new Map();
function zcodeCli() {
  if (process.env.ZCODE_CLI) return process.env.ZCODE_CLI;
  if (platform() === "darwin") return "/Applications/ZCode.app/Contents/Resources/glm/zcode.cjs";
  if (platform() === "win32" && process.env.LOCALAPPDATA)
    return join(process.env.LOCALAPPDATA, "Programs", "ZCode", "resources", "glm", "zcode.cjs");
  return null;
}
function zcodePluginReportsEnabled(cli, name) {
  const run = spawnSync(process.execPath, [cli, "plugins", "list"], { encoding: "utf8" });
  if (run.error || run.status !== 0) return false;
  return new RegExp(`^-\\s+${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}@\\S+\\s+\\[enabled\\]`, "m").test(run.stdout);
}
function zcodePlugin(pack) {
  if (zcodeCoverage.has(pack.name)) return zcodeCoverage.get(pack.name);
  const enabled = readJson(join(ZCODE_HOME(), "cli", "config.json"))?.plugins?.enabledPlugins ?? {};
  const ids = Object.keys(enabled).filter((id) => id.startsWith(`${pack.name}@`));
  let label = null;
  if (ids.length) {
    const on = ids.find((id) => enabled[id] === true);
    if (on) label = `ZCode plugin ${on}`;
  } else {
    const cache = join(ZCODE_HOME(), "cli", "plugins", "cache");
    const market = isDir(cache) ? readdirSync(cache).find((m) => isDir(join(cache, m, pack.name))) : undefined;
    const cli = zcodeCli();
    if (market && cli && isFile(cli) && zcodePluginReportsEnabled(cli, pack.name)) label = `ZCode plugin ${pack.name}@${market}`;
  }
  zcodeCoverage.set(pack.name, label);
  return label;
}

// Refresh before pruning copies: a failed plugin update must leave the old deployment intact.
// ZCode and Codex copy a local marketplace folder whole, with no filter: pointed at the
// checkout they took .git, .references and .scratch too (36,000 files, minutes per refresh,
// #319). They get this folder instead: the manifests and the skills' resource closure, at
// their checkout paths.
const localPluginDir = (pack) => join(pack.dir, "dist", "local-plugin");
function stageLocalPlugin(pack) {
  const out = localPluginDir(pack);
  const project = (file) => join(out, relative(pack.dir, file));
  const manifests = [".claude-plugin", ".codex-plugin", join(".agents", "plugins")].map((rel) => join(pack.dir, rel)).filter(isDir)
    .flatMap((dir) => readdirSync(dir, { recursive: true, withFileTypes: true }).filter((e) => e.isFile()).map((e) => join(e.parentPath ?? e.path, e.name)));
  const verbatim = new Set([...manifests, ...(pack.deploy.claudeFiles ?? []).map((rel) => resolve(pack.dir, rel))]);
  const extra = [...verbatim].map((file) => [project(file), readFileSync(file)]);
  const resources = agyResources(pack).filter((file) => !verbatim.has(file));
  if (projectionMatches(resources, project, [out], extra, pack)) return out;
  rmSync(out, { recursive: true, force: true });
  for (const dir of copyResources(resources, project, new Set(), pack)) mkdirSync(dir, { recursive: true });
  for (const [dest, bytes] of extra) { mkdirSync(dirname(dest), { recursive: true }); writeFileSync(dest, bytes); }
  return out;
}

function refreshCodex(pack, args) {
  const label = codexPlugin(pack);
  if (!label) return;
  const id = label.slice("Codex plugin ".length);
  const marketplace = id.split("@")[1];
  if (args.dryRun) { console.log(`\nwould refresh Codex plugin ${id}`); return; }
  const staged = stageLocalPlugin(pack);
  if (spawnSync("codex", ["--version"], { stdio: "ignore" }).error) {
    console.log(`  codex not on PATH: plugin refresh skipped (${id} stays as installed)`);
    if (!sameAppContent(staged, join(CODEX_HOME(), "plugins", "cache", marketplace, pack.name, pack.version))) {
      leftBehind.push({ app: `Codex (${pack.name})`, reason: "codex is not on PATH", finish: `codex plugin add ${id}` });
    }
    return;
  }
  const listing = JSON.parse(execFileSync("codex", ["plugin", "list", "--marketplace", marketplace, "--json"], { encoding: "utf8" }));
  const installed = listing.installed?.find((p) => p.pluginId === id && p.enabled);
  const source = installed?.source?.source === "local" ? real(installed.source.path) : null;
  if (source !== real(pack.dir) && source !== real(staged)) {
    throw new Error(`${id} must use this checkout as its local marketplace before deploy: codex plugin marketplace add ${staged}`);
  }
  const at = installed.installedPath || join(CODEX_HOME(), "plugins", "cache", installed.marketplaceName, installed.name, installed.version);
  if (source === real(staged) && sameAppContent(staged, at)) {
    console.log(`  Codex plugin ${id} is up to date`);
    return;
  }
  console.log(`\nrefreshing Codex plugin ${id}`);
  if (source !== real(staged)) {
    // Codex refuses a second source for a known marketplace; the plugin stays enabled between.
    const market = (...a) => execFileSync("codex", ["plugin", "marketplace", ...a], { stdio: "inherit" });
    market("remove", marketplace);
    try { market("add", staged); }
    catch (error) { market("add", pack.dir); throw error; }
  }
  execFileSync("codex", ["plugin", "add", id, "--json"], { stdio: "inherit" });
}

// ZCode: refresh the installed plugin from this checkout via its CLI. The marketplace update
// re-syncs the snapshot from the directory source; the plugin update then re-copies content at
// the same version (spike-confirmed), so no version bump is needed. A version change prints
// "restart zcode to apply" — skills load at session start. The closing `plugins enable` is
// idempotent and recovers an install left [disabled] (a foreign record with no config entry).
function zcodeAppServerCall(cli, method, params) {
  const env = { ...process.env };
  if (!env.ZCODE_BUILTIN_PROVIDER_CONFIG_FILE) {
    const builtinCfg = resolve(dirname(cli), "..", "config", "provider", "zcode-builtin.json");
    if (isFile(builtinCfg)) env.ZCODE_BUILTIN_PROVIDER_CONFIG_FILE = builtinCfg;
  }
  if (!env.ZCODE_PERSONAL_PROVIDER_CONFIG_FILE) {
    env.ZCODE_PERSONAL_PROVIDER_CONFIG_FILE = join(ZCODE_HOME(), "v2", "provider_config.json");
  }
  const run = spawnSync(process.execPath, [cli, "app-server", "--stdio"], {
    env,
    input: JSON.stringify({ id: 1, method, params }) + "\n",
    encoding: "utf8",
    timeout: 240000,
    windowsHide: true,
  });
  if (run.error) throw run.error;
  const reply = (run.stdout || "")
    .split(/\r?\n/)
    .filter(Boolean)
    .map((line) => { try { return JSON.parse(line); } catch { return null; } })
    .find((msg) => msg?.id === 1);
  if (run.status !== 0 && !reply) {
    throw new Error((run.stderr || run.stdout || `zcode app-server exited ${run.status}`).trim());
  }
  if (!reply) throw new Error(`zcode app-server returned no response for ${method}`);
  if (reply.error) throw new Error(reply.error.message || JSON.stringify(reply.error));
  const diagErr = Array.isArray(reply.result?.diagnostics)
    ? reply.result.diagnostics.find((d) => d?.level === "error" || d?.severity === "error")
    : null;
  if (diagErr) throw new Error(diagErr.message || JSON.stringify(diagErr));
  return reply.result;
}

function zcodeCacheUpToDate(pack, id, marketplace) {
  if (readJson(join(ZCODE_HOME(), "cli", "config.json"))?.plugins?.enabledPlugins?.[id] !== true) return false;
  const base = join(ZCODE_HOME(), "cli", "plugins", "cache", marketplace, pack.name);
  const versions = isDir(base) ? readdirSync(base).filter((v) => !v.startsWith(".")) : [];
  if (versions.length !== 1 || versions[0] !== pack.version) return false;
  // ZCode writes its own marketplace.json beside the copied files.
  return sameAppContent(localPluginDir(pack), join(base, pack.version), new Set(["marketplace.json"]));
}

function refreshZcode(pack, args) {
  const label = zcodePlugin(pack);
  if (!label) return;
  const id = label.slice("ZCode plugin ".length);
  const marketplace = id.split("@")[1];
  if (args.dryRun) { console.log(`\nwould refresh ZCode plugin ${id}`); return; }
  const staged = stageLocalPlugin(pack);
  // Adding a known marketplace from a new folder replaces its source in place.
  const known = readJson(join(ZCODE_HOME(), "cli", "plugins", "known_marketplaces.json"))?.marketplaces?.find((m) => m.id === marketplace)?.source;
  const repoint = known?.source === "directory" && real(known.path) === real(pack.dir);
  const sync = repoint ? ["add", staged] : ["update", marketplace];
  const cli = zcodeCli();
  if (!cli || !isFile(cli)) {
    console.log(`  zcode CLI not found (set ZCODE_CLI): plugin refresh skipped (${id} stays as installed)`);
    if (!zcodeCacheUpToDate(pack, id, marketplace)) {
      leftBehind.push({ app: `ZCode (${pack.name})`, reason: "its command was not found", finish: `set ZCODE_CLI to ZCode's zcode.cjs, then run: ${rerun()}` });
    }
    return;
  }
  if (!repoint && zcodeCacheUpToDate(pack, id, marketplace)) {
    console.log(`  ZCode plugin ${id} is up to date`);
    return;
  }
  console.log(`\nrefreshing ZCode plugin ${id}`);
  let finish = `node ${cli} plugins marketplace ${sync.join(" ")} && node ${cli} plugins update ${id} && node ${cli} plugins enable ${id}`;
  try {
    const mp = spawnSync(process.execPath, [cli, "plugins", "marketplace", ...sync], {
      encoding: "utf8",
      windowsHide: true,
    });
    if (mp.error) throw mp.error;
    if (mp.status === 0) {
      if (mp.stdout) process.stdout.write(mp.stdout);
      if (mp.stderr) process.stderr.write(mp.stderr);
      execFileSync(process.execPath, [cli, "plugins", "update", id], { stdio: "inherit" });
    } else if (/Unknown plugins command:\s*marketplace/i.test(`${mp.stderr || ""}\n${mp.stdout || ""}`)) {
      finish = rerun(); // This ZCode has no update command of its own to hand over.
      const ws = { workspacePath: pack.dir, workspaceKey: pack.dir };
      zcodeAppServerCall(cli, `plugins/marketplace/${sync[0]}`, { workspace: ws, ...(repoint ? { source: staged } : { marketplace }) });
      zcodeAppServerCall(cli, "plugins/update", { workspace: ws, pluginId: id });
    } else {
      throw new Error((mp.stderr || mp.stdout || `Command failed: plugins marketplace ${sync.join(" ")}`).trim());
    }
    execFileSync(process.execPath, [cli, "plugins", "enable", id], { stdio: "inherit" });
  } catch (error) {
    console.log(`  warning: ZCode plugin refresh did not finish (${String(error.message).split("\n")[0]})`);
    console.log(`  then run it yourself from a terminal on this machine:\n    ${finish}`);
    leftBehind.push({ app: `ZCode (${pack.name})`, reason: "its refresh did not finish", finish });
    return;
  }
  // Superseded version cache dirs linger after upgrades; keep only the newest.
  const base = join(ZCODE_HOME(), "cli", "plugins", "cache", marketplace, pack.name);
  const stale = (isDir(base) ? readdirSync(base).filter((v) => !v.startsWith(".")).sort(versionDesc) : []).slice(1);
  for (const version of stale) {
    console.log(`  prune   ${pack.name} ${version} (superseded cache dir)`);
    rmSync(join(base, version), { recursive: true, force: true });
  }
}

// DeepSeek Harness (dsh): profiles under $DSH_HOME/profiles/<name>/package.json declare
// active Cordis bundles in `dsh.profile.bundles`. A bare copy in ~/.dsh/skills (rank 400)
// or ~/.agents/skills (rank 500) silently shadows a bundled SkillProvider (rank 600), so
// an installed bundle counts as coverage and deploy stands down / prunes owned copies.
export const dshBundleName = (pack) => pack.deploy.dshPackage ?? `@smileynet/dsh-${pack.name}`;
function dshProfileDirs() {
  const dir = join(DSH_HOME(), "profiles");
  if (!isDir(dir)) return [];
  return readdirSync(dir).sort().map((n) => ({ name: n, dir: join(dir, n) })).filter((p) => isFile(join(p.dir, "package.json")));
}
function dshPlugin(pack) {
  const pkg = dshBundleName(pack);
  const hits = dshProfileDirs().filter((p) => {
    const manifest = readJson(join(p.dir, "package.json"));
    const bundles = manifest?.dsh?.profile?.bundles ?? [];
    return Array.isArray(bundles) && bundles.includes(pkg) && isDir(join(p.dir, "node_modules", ...pkg.split("/")));
  });
  return hits.length ? `DSH plugin ${pkg} (${hits.map((h) => h.name).join(", ")})` : null;
}
function refreshDsh(pack, args) {
  if (args.noDsh || !dshPlugin(pack)) return;
  if (args.dryRun) { console.log(`\nwould refresh DSH bundle ${dshBundleName(pack)}`); return; }
  dshDeploy(pack, { ...args, out: null, cmd: "build" });
  const out = join(pack.dir, "dist", "dsh-plugin"), pkg = dshBundleName(pack);
  for (const profile of dshProfileDirs()) {
    // A linked bundle reads the build just written; a copied one stays as it was.
    const at = join(profile.dir, "node_modules", ...pkg.split("/"));
    if (isDir(at) && !sameAppContent(out, at, new Set(["node_modules"]))) {
      leftBehind.push({ app: `DSH profile ${profile.name} (${pack.name})`, reason: "it holds its own copy of the bundle", finish: `dsh plugin --profile ${profile.name} add ${out}` });
    }
  }
}

// Qwen Code: extensions live under $QWEN_HOME/extensions/<name>/ (linked or copied) with
// activation state in $QWEN_HOME/extension-store/state.json or extension-enablement.json.
// Extension skills register as `<ext>:<name>` while ~/.agents/skills registers bare `<name>`,
// causing 2x discovery if both exist; counting an enabled extension avoids ~/.agents/skills.
function qwenExtensionDir(name) {
  const extDir = join(QWEN_HOME(), "extensions", name);
  const meta = readJson(join(extDir, ".qwen-extension-install.json"));
  if (meta?.type === "link" && typeof meta.source === "string") return meta.source;
  return extDir;
}
function qwenPlugin(pack) {
  const store = readJson(join(QWEN_HOME(), "extension-store", "state.json"));
  if (store?.extensions && typeof store.extensions === "object") {
    const entry = Object.values(store.extensions).find((e) => e?.name === pack.name);
    if (entry) {
      if (entry.defaultActivation === "disabled") return null;
      const at = qwenExtensionDir(pack.name);
      return isFile(join(at, "qwen-extension.json")) ? `Qwen extension ${pack.name}` : null;
    }
  }
  const enablement = readJson(join(QWEN_HOME(), "extensions", "extension-enablement.json"));
  const rec = enablement?.[pack.name];
  if (rec?.overrides?.some((o) => o === "!*" || o === "!**")) return null;
  const at = qwenExtensionDir(pack.name);
  return isFile(join(at, "qwen-extension.json")) ? `Qwen extension ${pack.name}` : null;
}
function refreshQwen(pack, args) {
  if (args.noQwen || !qwenPlugin(pack)) return;
  const native = isFile(join(pack.dir, "qwen-extension.json"));
  if (args.dryRun) { if (!native) console.log(`\nwould refresh Qwen extension ${pack.name}`); return; }
  if (!native) qwenDeploy(pack, { ...args, out: null, cmd: "build" });
  const target = native ? pack.dir : join(pack.dir, "dist", "qwen-extension"), at = qwenExtensionDir(pack.name);
  // A link reads the target directly; the whole checkout is never compared with a copy of it.
  if (real(at) !== real(target) && (native || !sameAppContent(target, at, new Set([".qwen-extension-install.json"])))) {
    leftBehind.push({ app: `Qwen (${pack.name})`, reason: "its extension is not linked to this checkout", finish: `qwen extensions link ${target}` });
  }
}

// A plugin harness must not inherit another harness's bare copies through a root symlink.
function separatePluginRoots(pack, args) {
  for (const h of HARNESSES()) {
    if (!h.plugin?.(pack) || !exists(h.own) || !lstatSync(h.own).isSymbolicLink()) continue;
    console.log(`\n${args.dryRun ? "would separate" : "separating"} ${h.id} skill root ${h.own} from ${real(h.own)}`);
    if (args.dryRun) continue;
    const target = real(h.own);
    const staged = mkdtempSync(join(dirname(h.own), ".skills-detached-"));
    try {
      cpSync(target, staged, { recursive: true });
      unlinkSync(h.own);
      try { renameSync(staged, h.own); }
      catch (error) {
        symlinkSync(target, h.own, platform() === "win32" ? "junction" : "dir");
        throw error;
      }
    } finally { rmSync(staged, { recursive: true, force: true }); }
  }
}

// Which harnesses read an arbitrary root: exact user roots, or <proj>/<dir>/skills patterns.
function readersOf(root, harnesses) {
  const r = resolve(root);
  return harnesses.filter((h) => h.reads.some((x) => real(x.root) === real(r)) ||
    (basename(r) === "skills" && h.project.includes(basename(dirname(r))) && resolve(dirname(dirname(r))) !== resolve(HOME)));
}

// Pick the roots: every present harness gets exactly one verified copy (none if this pack is
// its plugin) and never two of any kind. A missing skill costs more than a duplicate one, so
// when they conflict (two harnesses sharing a root, one with the plugin) the copy wins.
// Smallest cost, then fewest roots, wins. Roots are compared by real path.
function chooseRoots(present, candidates) {
  let best = null;
  for (let mask = 0; mask < 1 << candidates.length; mask++) {
    const chosen = candidates.filter((_, i) => mask & (1 << i)).map(real);
    let violations = 0;
    for (const h of present) {
      const reads = h.reads.filter((x, i) => h.reads.findIndex((y) => real(y.root) === real(x.root)) === i);
      const all = reads.filter((x) => chosen.includes(real(x.root))).length;
      const verified = reads.filter((x) => !x.claimed && chosen.includes(real(x.root))).length;
      violations += h.covered ? all : (verified < 1 ? 2 : 0) + Math.max(0, all - 1);
    }
    const score = [violations, chosen.length, mask];
    if (!best || score[0] < best.score[0] || (score[0] === best.score[0] && score[1] < best.score[1])) {
      best = { chosen: candidates.filter((_, i) => mask & (1 << i)), score };
    }
  }
  return best;
}

// --- Ownership manifest ------------------------------------------------------------------
const manifestName = (pack) => `.installed-by-${pack.name}.json`;
const resourceName = (pack) => `.resources-${pack.name}`;
const readOwned = (pack, root) => readJson(join(root, manifestName(pack)))?.installed ?? [];
function writeOwned(pack, root, names, mode, resources) {
  writeFileSync(join(root, manifestName(pack)), JSON.stringify({
    installer: `deploy.mjs ${DEPLOY_VERSION}`, pack: pack.name, repo: pack.dir, mode,
    installedAt: new Date().toISOString(), installed: names.slice().sort(), resources,
  }, null, 2) + "\n");
}
function rmIfExists(p) { if (exists(p)) { rmSync(p, { recursive: true, force: true }); return ""; } return " (already gone)"; }

// A dangling link whose target lies inside this pack's checkout was left by an earlier deploy
// of this pack, for a skill since renamed or removed. Any other link is not provably ours.
function deadLinks(pack, root) {
  if (!isDir(root)) return [];
  const homes = [resolve(pack.dir), real(pack.dir)];
  return readdirSync(root).map((name) => ({ name, path: join(root, name) })).filter(({ path }) => lstatSync(path).isSymbolicLink() && !existsSync(path))
    .map((link) => ({ ...link, target: resolve(root, readlinkSync(link.path)) }))
    .filter(({ target }) => homes.some((home) => target.startsWith(home + sep)));
}
function removeDeadLinks(links, dryRun) {
  for (const { name, path, target } of links) {
    console.log(`  remove  dead link ${name} -> ${target}${dryRun ? " (dry-run)" : ""}`);
    if (!dryRun) unlinkSync(path);
  }
}

// Take back every copy this pack put in `root`, and its manifest. Never touches foreign dirs.
function release(pack, root, why, dryRun) {
  const names = readOwned(pack, root), links = deadLinks(pack, root);
  if (!names.length && !links.length) return;
  console.log(`\nroot: ${root}  (${why})`);
  removeDeadLinks(links, dryRun);
  for (const n of names) console.log(`  remove  ${n}${dryRun ? "" : rmIfExists(join(root, n))}`);
  if (!dryRun) {
    if (readJson(join(root, manifestName(pack)))?.resources === resourceName(pack)) rmIfExists(join(root, resourceName(pack)));
    rmSync(join(root, manifestName(pack)), { force: true });
  }
}

function installRoot(pack, root, args) {
  const resources = agyResources(pack);
  const owned = new Set(readOwned(pack, root));
  const refusedSet = new Set(pack.skills.filter((s) => exists(join(root, s.name)) && !owned.has(s.name) && !args.force).map((s) => s.name));
  const installedSkills = pack.skills.filter((s) => !refusedSet.has(s.name));
  const ownerOf = (file) => pack.skills.find((s) => file === s.src || file.startsWith(s.src + sep));
  const installedFiles = resources.filter((file) => { const sk = ownerOf(file); return Boolean(sk && !refusedSet.has(sk.name)); });
  const sharedFiles = resources.filter((file) => !ownerOf(file));
  // Cross-skill links from installed skills into refused foreign dirs project into .resources-<pack>.
  const refusedLinked = new Set();
  if (refusedSet.size) {
    const queue = [...installedFiles, ...sharedFiles];
    const visited = new Set();
    const collect = (at) => {
      if (isDir(at)) { for (const f of resources) if (f.startsWith(at + sep)) collect(f); return; }
      const sk = ownerOf(at);
      if (sk && refusedSet.has(sk.name) && !refusedLinked.has(at)) { refusedLinked.add(at); queue.push(at); }
    };
    while (queue.length) {
      const file = queue.pop();
      if (visited.has(file) || !file.endsWith(".md")) continue;
      visited.add(file);
      markdownResources(readFileSync(file, "utf8"), (target) => { collect(resolve(dirname(file), target)); });
    }
  }
  const sharedAndRefused = installedFiles.length ? [...sharedFiles, ...refusedLinked] : [];
  const projectedFiles = [...installedFiles, ...sharedAndRefused];
  let hasShared = sharedAndRefused.length > 0;
  if (installedFiles.length) for (const file of projectedFiles.filter((f) => f.endsWith(".md"))) markdownResources(readFileSync(file, "utf8"), (target) => {
    const source = resolve(dirname(file), target);
    const rel = relative(pack.dir, source);
    if (rel && rel !== ".." && !rel.startsWith(".." + sep) && isExcludedPackagePath(rel)) return;
    if (isDir(source)) {
      const sk = ownerOf(source);
      if (!sk || refusedSet.has(sk.name)) hasShared = true;
    }
  });
  const sharedRoot = join(root, resourceName(pack));
  const ownsShared = readJson(join(root, manifestName(pack)))?.resources === resourceName(pack);
  if (hasShared && exists(sharedRoot) && !ownsShared) throw new PackError(`refusing foreign resource directory: ${sharedRoot}`);
  const project = (file) => {
    const sk = ownerOf(file);
    return sk && !refusedSet.has(sk.name) ? join(root, sk.name, relative(sk.src, file)) : join(sharedRoot, relative(pack.dir, file));
  };
  const manifest = readJson(join(root, manifestName(pack)));
  const targets = [...installedSkills.map((s) => join(root, s.name)), ...(hasShared ? [sharedRoot] : [])];
  if (!args.link && manifest?.mode === "copy" && manifest.resources === (hasShared ? resourceName(pack) : undefined) &&
      JSON.stringify(readOwned(pack, root).slice().sort()) === JSON.stringify(installedSkills.map((s) => s.name).sort()) &&
      projectionMatches(projectedFiles, project, targets, [], pack)) {
    console.log(`\nroot: ${root}  (up to date)`);
    return;
  }
  let copied = false;
  const directories = new Set();
  if (!args.dryRun) mkdirSync(root, { recursive: true });
  const desired = new Set(pack.skills.map((s) => s.name));
  console.log(`\nroot: ${root}  (${args.dryRun ? "dry-run" : args.link ? "link" : "copy"})`);
  for (const n of owned) if (!desired.has(n)) console.log(`  prune   ${n}${args.dryRun ? "" : rmIfExists(join(root, n))}`);
  removeDeadLinks(deadLinks(pack, root), args.dryRun);
  // Record ONLY what was installed: a refused foreign dir must never become "owned" (ticket 26).
  const installed = [];
  let refused = 0;
  for (const s of pack.skills) {
    const dest = join(root, s.name);
    if (refusedSet.has(s.name)) {
      console.log(`  refused ${s.name} (exists, not installed by ${pack.name}; --force to override)`);
      refused++;
      continue;
    }
    installed.push(s.name);
    if (args.dryRun) { console.log(`  ${exists(dest) ? "replace" : "create "} ${s.name}`); continue; }
    rmIfExists(dest);
    let action = "copied ";
    let linked = false;
    if (args.link) {
      try { symlinkSync(s.src, dest, platform() === "win32" ? "junction" : "dir"); action = "linked "; linked = true; }
      catch { action = "copied  (link failed, fell back to copy)"; }
    }
    if (!linked) {
      if (!copied && hasShared) {
        rmIfExists(sharedRoot);
        copyResources(sharedAndRefused, project, directories, pack);
      }
      copied = true;
      copyResources(installedFiles.filter((file) => file.startsWith(s.src + sep)), project, directories, pack);
    }
    console.log(`  ${action} ${s.name}`);
  }
  if (!args.dryRun) {
    for (const target of directories) {
      const roots = installed.map((name) => join(root, name));
      if (copied && hasShared) roots.push(sharedRoot);
      if (roots.some((base) => target === base || target.startsWith(base + sep))) mkdirSync(target, { recursive: true });
    }
    if ((!copied || !hasShared) && ownsShared) rmIfExists(sharedRoot);
    writeOwned(pack, root, installed, args.link ? "link" : "copy", copied && hasShared ? resourceName(pack) : undefined);
  }
  if (refused) console.log(`  ${refused} refused (foreign dirs); re-run with --force to overwrite.`);
}

// --- Commands ----------------------------------------------------------------------------
function doInstall(pack, args) {
  if (!pack.skills.length) { console.error(`no skills found for ${pack.name}`); process.exit(1); }
  const errors = [...lint(pack), ...inspectPortfolio(pack, args).findings];
  if (errors.length) { console.error("install aborted, lint failed:"); for (const e of errors) console.error("  - " + e); process.exit(1); }
  if (!args.preflighted) preflightInstall(pack, args);
  if (!args.roots.length) {
    verifyClaudeSource(pack, args);
    refreshCodex(pack, args);
    refreshZcode(pack, args);
    refreshDsh(pack, args);
    refreshQwen(pack, args);
    if (!args.allowDual) separatePluginRoots(pack, args);
  }
  const harnesses = HARNESSES().map((h) => ({ ...h, covered: !args.allowDual && h.plugin ? h.plugin(pack) : null }));

  if (args.roots.length) {
    for (const root of args.roots) {
      const via = readersOf(root, harnesses).find((h) => h.covered);
      if (!via) { installRoot(pack, root, args); continue; }
      const why = `skipped: ${via.covered} is installed; --allow-dual to copy anyway`;
      if (readOwned(pack, root).length) release(pack, root, why, args.dryRun);
      else console.log(`\nroot: ${root}  (${why})`);
    }
  } else {
    const present = harnesses.filter((h) => isDir(h.home));
    const candidates = uniqReal([...present.map((h) => h.own), SHARED()]);
    let chosen;
    if (!present.length) { chosen = [SHARED()]; console.log("no known harness found; using the shared ~/.agents/skills"); }
    else {
      const best = chooseRoots(present, candidates);
      chosen = best.chosen;
      for (const h of present) {
        const copies = chosen.filter((r) => h.reads.some((x) => real(x.root) === real(r)));
        const via = h.covered ?? (chosen.filter((r) => h.reads.some((x) => !x.claimed && real(x.root) === real(r))).map(tilde).join(", ") || "nothing");
        const dup = h.covered && copies.length ? `  (also sees the copy in ${copies.map(tilde).join(", ")}: twice)` : "";
        console.log(`  ${h.id.padEnd(8)} <- ${via}${dup}`);
      }
      if (best.score[0]) console.log("warning: no set of roots gives every harness exactly one copy here (a shared or symlinked root); see `deploy.mjs audit`");
    }
    for (const root of chosen) installRoot(pack, root, args);
    const known = [...new Set(HARNESSES().flatMap((h) => h.reads.map((x) => x.root)))];
    const chosenReal = chosen.map(real);
    for (const root of known) if (!chosenReal.includes(real(root))) release(pack, root, "not needed: each harness that reads it has its copy elsewhere", args.dryRun);
    if (!args.noAgy && isDir(join(HOME, ".gemini"))) agyDeploy(pack, { ...args, cmd: "install" });
    if (!args.noKirocrew && isDir(KIROCREW_HOME())) kirocrewDeploy(pack, { ...args, out: null, cmd: "install" });
  }
  console.log(`\n${args.dryRun ? "(dry-run) would install" : "installed"} ${pack.skills.length} skills.`);
}

// A file, because auto-sync timers and GUI-started agents never read shell profiles.
const SKIP_FLAGS = { agy: "noAgy", kirocrew: "noKirocrew", dsh: "noDsh", qwen: "noQwen" };
function skipNotInUse(args) {
  const path = join(HOME, ".config", "grey-matter", "harnesses.json");
  if (!exists(path)) return;
  const names = readJson(path)?.notInUse;
  if (!Array.isArray(names)) { console.log(`warning: ignoring ${tilde(path)}: expected {"notInUse": [...]}`); return; }
  for (const name of names) {
    if (!Object.hasOwn(SKIP_FLAGS, name)) { console.log(`warning: ${tilde(path)}: unknown harness ${JSON.stringify(name)}; use ${Object.keys(SKIP_FLAGS).join(", ")}`); continue; }
    args[SKIP_FLAGS[name]] = true;
    console.log(`${name} skipped: marked not in use in ${tilde(path)}`);
  }
}

function preflightInstall(pack, args) {
  agyResources(pack); // Resolve the resource closure before any installed target changes.
  if (!args.roots.length && !args.noAgy) {
    const reason = antigravityBlock();
    if (reason) {
      console.warn("Antigravity skipped: " + reason);
      // A work machine is a deliberate stop; the other reasons leave a personal install stale.
      if (reason !== "work machine" && isDir(join(HOME, ".gemini", "config", "plugins", pack.name))) {
        leftBehind.push({ app: `Antigravity (${pack.name})`, reason, finish: `set the machine policy (docs/agents/distribution-maintenance.md), then run: ${rerun()}` });
      }
      args.noAgy = true;
    }
  }
  if (!args.roots.length && !args.noAgy && isDir(join(HOME, ".gemini"))) {
    agyDeploy(pack, { ...args, cmd: "validate" });
  }
}

function knownRoots(args) {
  return args.roots.length ? args.roots : [...new Set(HARNESSES().flatMap((h) => h.reads.map((x) => x.root)))];
}

function doList(pack, args) {
  for (const root of knownRoots(args)) {
    const names = readOwned(pack, root);
    if (!names.length && !args.roots.length) continue;
    console.log(`\nroot: ${root}`);
    if (!names.length) { console.log(`  (nothing installed by ${pack.name})`); continue; }
    const m = readJson(join(root, manifestName(pack)));
    console.log(`  installed ${names.length} (mode: ${m.mode}, at ${m.installedAt}):`);
    for (const n of names) console.log(`    ${n}`);
  }
}

function doUninstall(pack, args) {
  for (const root of knownRoots(args)) {
    if (!readOwned(pack, root).length) { if (args.roots.length) console.log(`\nroot: ${root}  (nothing to uninstall)`); continue; }
    release(pack, root, args.dryRun ? "dry-run" : "uninstall", args.dryRun);
  }
}

function markdownResources(text, visit) {
  const code = [...text.matchAll(/```[\s\S]*?```|~~~[\s\S]*?~~~|`[^`\n]*`/g)].map((m) => [m.index, m.index + m[0].length]);
  return text.replace(/(\[[^\[\]]*\]\()([^)]+)(\))/g, (whole, open, value, close, offset) => {
    if (code.some(([start, end]) => start <= offset && offset < end)) return whole;
    const href = value.trim().split(/\s+/)[0];
    const target = href.split("#")[0];
    if (!target || /^[a-z][a-z\d+.-]*:/i.test(target) || /[<>]/.test(target)) return whole;
    if (!target.includes("/") && !/\.[a-z\d]+$/i.test(target)) return whole;
    const rewritten = visit(decodeURIComponent(target));
    return rewritten === undefined ? whole : open + value.replace(href, encodeURI(rewritten) + href.slice(target.length)) + close;
  });
}

const EXCLUDED_PACKAGE_RE = /^(?:\.tickets(?:\/|$)|docs\/plan\.md$|docs\/[^/]+\.html$|docs\/agents\/(?:research|handoffs)(?:\/|$))/;

export function isExcludedPackagePath(rel) {
  const norm = String(rel).split(sep).join("/").replace(/^\.\//, "");
  return EXCLUDED_PACKAGE_RE.test(norm);
}

function repositoryBaseUrl(pack) {
  const raw = typeof pack?.manifest?.repository === "string"
    ? pack.manifest.repository
    : pack?.manifest?.repository?.url;
  if (typeof raw !== "string" || !raw.trim()) return null;
  return raw.trim().replace(/^git\+/, "").replace(/\.git$/i, "").replace(/\/+$/, "");
}

export function externalResourceUrl(pack, rel, isDirectory = false) {
  const base = repositoryBaseUrl(pack);
  if (!base) return undefined;
  const ref = /^\d+\.\d+\.\d+/.test(String(pack?.version ?? "")) ? `v${pack.version}` : "main";
  const norm = String(rel).split(sep).join("/").replace(/^\/+|\/+$/g, "");
  return `${base}/${isDirectory ? "tree" : "blob"}/${ref}/${norm}`;
}

export function agyResources(pack) {
  const files = new Set();
  const directories = new Set();
  const include = (at) => {
    const rel = relative(pack.dir, at);
    if (rel === ".." || rel.startsWith(".." + sep)) throw new PackError(`package resource escapes pack: ${at}`);
    if (isExcludedPackagePath(rel)) return;
    if (!exists(at)) throw new PackError(`package resource missing: ${rel}`);
    if (!real(at).startsWith(real(pack.dir) + sep)) throw new PackError(`package resource escapes pack: ${at}`);
    if (isDir(at)) {
      if (directories.has(real(at))) return;
      directories.add(real(at));
      for (const name of readdirSync(at)) include(join(at, name));
      return;
    }
    if (files.has(at)) return;
    if (!isFile(at)) throw new PackError(`package resource missing: ${rel}`);
    files.add(at);
    if (!at.endsWith(".md")) return;
    markdownResources(readFileSync(at, "utf8"), (target) => { include(resolve(dirname(at), target)); });
  };
  for (const skill of pack.skills) include(skill.src);
  for (const file of [...legalFiles(pack), ...(pack.deploy.runtimeFiles ?? [])]) include(resolve(pack.dir, file));
  return [...files].sort();
}

// Both copy-mode roots and plugin packages relocate the same closed set of resources.
function projectResource(pack, file, skillRoot, sharedRoot) {
  const skill = pack.skills.find((s) => file === s.src || file.startsWith(s.src + sep));
  return skill ? join(skillRoot, skill.name, relative(skill.src, file)) : join(sharedRoot, relative(pack.dir, file));
}

export function rewriteMarkdownResources(pack, file, dest, project, directories = null, onMissingDir = null) {
  return markdownResources(readFileSync(file, "utf8"), (target) => {
    const source = resolve(dirname(file), target);
    const rel = pack ? relative(pack.dir, source) : "";
    if (pack && rel && !rel.startsWith(".." + sep) && rel !== ".." && isExcludedPackagePath(rel)) {
      return externalResourceUrl(pack, rel, isDir(source));
    }
    const relocated = project(source);
    if (isDir(source)) {
      if (directories) directories.add(relocated);
      if (onMissingDir && !isDir(relocated)) onMissingDir(relocated);
    }
    return relative(dirname(dest), relocated).split(sep).join("/") || ".";
  });
}

function copyResources(files, project, directories = new Set(), pack = null) {
  for (const file of files) {
    const dest = project(file);
    mkdirSync(dirname(dest), { recursive: true });
    cpSync(file, dest, { dereference: true });
    if (file.endsWith(".md")) writeFileSync(dest, rewriteMarkdownResources(pack, file, dest, project, directories));
  }
  return directories;
}

function projectionMatches(files, project, roots, extra = [], pack = null) {
  const expected = new Map(extra);
  let directoriesExist = true;
  for (const file of files) {
    const dest = project(file);
    const bytes = file.endsWith(".md")
      ? Buffer.from(rewriteMarkdownResources(pack, file, dest, project, null, () => { directoriesExist = false; }))
      : readFileSync(file);
    expected.set(dest, bytes);
  }
  if (!directoriesExist || roots.some((root) => !isDir(root) || lstatSync(root).isSymbolicLink())) return false;
  const actual = roots.flatMap((root) => readdirSync(root, { recursive: true, withFileTypes: true })
    .filter((entry) => !entry.isDirectory()).map((entry) => join(entry.parentPath ?? entry.path, entry.name)));
  return actual.length === expected.size && actual.every((file) => lstatSync(file).isFile() && expected.has(file) && expected.get(file).equals(readFileSync(file)));
}

function isAgyLockError(text = "", code = "") {
  return ["EACCES", "EPERM", "EBUSY", "ENOTEMPTY"].includes(code) ||
    /access is denied|being used by another process|EACCES|EPERM|EBUSY/i.test(text);
}

function agyLockHandoff(pack, out, dest, hasAgy) {
  console.log(`  warning: agy plugin ${pack.name} could not be replaced (directory locked by a running Antigravity process)`);
  console.log(`  close Antigravity and run from a terminal on this machine:`);
  const finish = hasAgy ? `agy plugin install ${out}` : `node scripts/deploy.mjs agy install`;
  console.log(`    ${finish}`);
  leftBehind.push({ app: `Antigravity (${pack.name})`, reason: "it is open and locks its plugin folder; close it first", finish });
  console.log(`  staged bundle is validated at ${tilde(out)}; existing install at ${tilde(dest)} was left intact`);
}

// Flat skills preserve native command names; linked resources are projected with them.
function agyDeploy(pack, args) {
  if (args.cmd !== "build") {
    const reason = antigravityBlock();
    if (reason) throw new PackError("Antigravity blocked: " + reason);
  }
  const out = args.out ?? join(pack.dir, "dist", "agy-plugin");
  const errors = lint(pack);
  if (errors.length) { console.error("agy build aborted, lint failed:"); for (const e of errors) console.error("  - " + e); process.exit(1); }
  const m = pack.manifest;
  const extraFiles = [];
  const logoSource = [".claude-plugin/icon.svg", ".claude-plugin/icon.png"].map((rel) => join(pack.dir, rel)).find((p) => isFile(p));
  const logoRel = logoSource ? `assets/logo${logoSource.endsWith(".svg") ? ".svg" : ".png"}` : null;
  if (logoSource && logoRel) extraFiles.push([join(out, logoRel), readFileSync(logoSource)]);
  const kimiPrompts = readJson(join(pack.dir, ".kimi-plugin", "kimi.plugin.json"))?.interface?.tryPrompts;
  const suggestedPrompts = Array.isArray(pack.deploy.agySuggestedPrompts) ? pack.deploy.agySuggestedPrompts : (Array.isArray(kimiPrompts) ? kimiPrompts : null);
  if (pack.deploy.agyHooks) {
    const manifestSrc = resolve(pack.dir, pack.deploy.agyHooks.manifest);
    if (!isFile(manifestSrc)) throw new PackError(`agyHooks manifest missing: ${pack.deploy.agyHooks.manifest}`);
    extraFiles.push([join(out, "hooks.json"), readFileSync(manifestSrc)]);
    for (const rel of pack.deploy.agyHooks.files ?? []) {
      const src = resolve(pack.dir, rel);
      if (!isFile(src)) throw new PackError(`agyHooks file missing: ${rel}`);
      extraFiles.push([join(out, "hooks", basename(rel)), readFileSync(src)]);
    }
  }
  for (const rel of pack.deploy.agyRules ?? []) {
    const src = resolve(pack.dir, rel);
    if (!isFile(src)) throw new PackError(`agyRules file missing: ${rel}`);
    extraFiles.push([join(out, "rules", basename(rel)), readFileSync(src)]);
  }
  const agyManifest = {
    name: m.name, displayName: m.displayName ?? m.name, version: m.version, description: m.description,
    author: m.author, keywords: m.keywords, repository: m.repository, license: m.license,
    ...(logoRel ? { logo: logoRel } : {}),
    ...(suggestedPrompts?.length ? { suggestedPrompts } : {}),
  };
  console.log(`\nagy plugin: ${tilde(out)}  (${pack.skills.length} skills, v${m.version})`);
  const resources = agyResources(pack);
  // Root AGENTS.md is reference material, not an active Antigravity rules file.
  const project = (file) => file === join(pack.dir, "AGENTS.md") ? join(out, resourceName(pack), "AGENTS.md") : projectResource(pack, file, join(out, "skills"), out);
  if (args.dryRun) return;
  const manifestPath = join(out, "plugin.json"), manifestBytes = JSON.stringify(agyManifest, null, 2) + "\n";
  const allExtra = [[manifestPath, Buffer.from(manifestBytes)], ...extraFiles];
  if (!projectionMatches(resources, project, [out], allExtra, pack)) {
    rmSync(out, { recursive: true, force: true });
    mkdirSync(join(out, "skills"), { recursive: true });
    for (const target of copyResources(resources, project, new Set(), pack)) mkdirSync(target, { recursive: true });
    for (const [dest, bytes] of allExtra) {
      mkdirSync(dirname(dest), { recursive: true });
      writeFileSync(dest, bytes);
    }
  }
  if (args.cmd === "build") return;
  const hasAgy = spawnSync("agy", ["--version"], { stdio: "ignore" }).error?.code !== "ENOENT";
  if (hasAgy) execFileSync("agy", ["plugin", "validate", out, "--strict"], { stdio: "inherit" });
  if (args.cmd === "validate") return;
  const dest = join(HOME, ".gemini", "config", "plugins", pack.name);
  if (sameAppContent(out, dest, new Set([manifestName(pack)]))) { console.log(`  agy plugin ${pack.name} is up to date`); return; }
  if (hasAgy) {
    const res = spawnSync("agy", ["plugin", "install", out], { encoding: "utf8" });
    if (res.stdout) process.stdout.write(res.stdout);
    if (res.stderr) process.stderr.write(res.stderr);
    if (res.error || res.status !== 0) {
      const detail = `${res.stderr || ""}\n${res.stdout || ""}\n${res.error?.message || ""}`;
      if (isAgyLockError(detail, res.error?.code)) { agyLockHandoff(pack, out, dest, true); return; }
      throw new PackError(`agy plugin install failed for ${pack.name}: ${(res.stderr || res.stdout || res.error?.message || `exit ${res.status}`).trim()}`);
    }
  } else {
    const marker = join(dest, manifestName(pack));
    const owned = !lstatSync(dest, { throwIfNoEntry: false })?.isSymbolicLink() && readJson(marker)?.agyPlugin === pack.name;
    if (exists(dest) && !owned && !args.force) {
      console.log(`  refused ${tilde(dest)} (exists, not installed by ${pack.name}; --force to override)`);
      leftBehind.push({ app: `Antigravity (${pack.name})`, reason: `${tilde(dest)} was not installed by this tool`, finish: `check that folder, then run: ${rerun()} --force` });
      return;
    }
    try {
      rmSync(dest, { recursive: true, force: true });
      cpSync(out, dest, { recursive: true });
      writeFileSync(marker, JSON.stringify({ agyPlugin: pack.name, version: pack.version }, null, 2) + "\n");
      console.log(`  copied to ${tilde(dest)} (agy not on PATH)`);
    } catch (err) {
      if (isAgyLockError(err?.message, err?.code)) { agyLockHandoff(pack, out, dest, false); return; }
      throw err;
    }
  }
}

// Kiro Crew: an app directory (app.json + skills/) that the gateway registers on enable.
// Same closed resource set and link rewriting as agy. Kiro Crew agents see a skill only through
// the skill:// entries the app registers, not by scanning ~/.kiro/skills, so this is their copy.
export function kirocrewAppManifest(pack) {
  const m = pack.manifest;
  const author = typeof m.author === "string" ? m.author : m.author?.name;
  return {
    name: m.name, version: m.version, displayName: m.displayName ?? m.name, description: m.description,
    ...(author ? { author } : {}), ...(m.license ? { license: m.license } : {}),
    tags: m.keywords ?? [], defaultEnabled: false,
    skills: pack.skills.map((s) => `skills/${s.name}`),
  };
}

const KIROCREW_HOME = () => process.env.KIROCREW_HOME || join(HOME, ".kiro", "crew");

export function resolveKirocrewBin(env = process.env, plat = platform()) {
  const override = env.KIROCREW_BIN?.trim().replace(/^"(.*)"$/, "$1");
  if (override) return override;
  if (plat !== "win32") return "kirocrew";
  const entries = (env.PATH || env.Path || "")
    .split(";")
    .map((entry) => entry.trim().replace(/^"(.*)"$/, "$1"))
    .filter(Boolean);
  for (const dir of entries) {
    for (const name of ["kirocrew.cmd", "kirocrew.bat", "kirocrew.exe"]) {
      const candidate = join(dir, name);
      if (isFile(candidate)) return candidate;
    }
  }
  return null;
}

export function runKirocrew(bin, appArgs, { plat = platform(), env = process.env } = {}) {
  const argv = ["app", ...appArgs];
  if (plat !== "win32" || !/\.(cmd|bat)$/i.test(bin)) {
    return spawnSync(bin, argv, { encoding: "utf8", windowsHide: true, env });
  }
  if (!isFile(bin)) {
    const err = new Error(`spawn ${bin} ENOENT`);
    err.code = "ENOENT";
    return { status: null, stdout: "", stderr: "", error: err };
  }
  for (const part of [bin, ...argv]) {
    if (typeof part !== "string" || /[\r\n\0"%]/.test(part)) {
      return {
        status: 1,
        stdout: "",
        stderr: "error: unsafe character in kirocrew argument",
        error: new Error("unsafe character in kirocrew argument"),
      };
    }
  }
  const comspec = env.ComSpec || env.COMSPEC || "cmd.exe";
  const quoted = [bin, ...argv].map((v) => `"${v}"`).join(" ");
  return spawnSync(comspec, ["/d", "/v:off", "/s", "/c", `"${quoted}"`], {
    encoding: "utf8",
    windowsHide: true,
    windowsVerbatimArguments: true,
    env,
  });
}

function kirocrewMissing(pack, out) {
  console.log("  kirocrew not on PATH; built only. Install: kirocrew app install " + out);
  const at = join(KIROCREW_HOME(), "apps", pack.name);
  if (isDir(at) && !sameAppContent(out, at)) {
    leftBehind.push({ app: `Kiro Crew (${pack.name})`, reason: "kirocrew is not on PATH", finish: `kirocrew app uninstall ${pack.name} && kirocrew app install ${out} && kirocrew app enable ${pack.name}` });
  }
}

function kirocrewDeploy(pack, args) {
  const out = args.out ?? join(pack.dir, "dist", "kirocrew-app");
  const errors = lint(pack);
  if (errors.length) { console.error("kirocrew build aborted, lint failed:"); for (const e of errors) console.error("  - " + e); process.exit(1); }
  console.log(`\nkirocrew app: ${tilde(out)}  (${pack.skills.length} skills, v${pack.version})`);
  const resources = agyResources(pack);
  const project = (file) => projectResource(pack, file, join(out, "skills"), out);
  if (args.dryRun) return;
  rmSync(out, { recursive: true, force: true });
  mkdirSync(join(out, "skills"), { recursive: true });
  for (const target of copyResources(resources, project, new Set(), pack)) mkdirSync(target, { recursive: true });
  // A curated .kiro-crew/app.json (permissions, dependencies, startWith) ships verbatim; its
  // skills must match the staged folders, which scripts/check-crew-app.mjs verifies.
  const curated = join(pack.dir, ".kiro-crew", "app.json");
  if (isFile(curated)) cpSync(curated, join(out, "app.json"));
  else writeFileSync(join(out, "app.json"), JSON.stringify(kirocrewAppManifest(pack), null, 2) + "\n");
  if (args.cmd !== "install") return;
  const bin = resolveKirocrewBin();
  if (!bin) return kirocrewMissing(pack, out);
  const kc = (...a) => runKirocrew(bin, a);
  const probe = kc("list");
  if (probe.error?.code === "ENOENT") return kirocrewMissing(pack, out);
  const info = kc("info", pack.name);
  let state = null;
  if (info.status === 0) { try { state = JSON.parse(info.stdout.slice(info.stdout.indexOf("{"))); } catch { state = {}; } }
  const current = state && sameAppContent(out, join(KIROCREW_HOME(), "apps", pack.name));
  if (current && state.enabled) { console.log(`  app ${pack.name} is up to date and enabled`); return; }
  // An unchanged install only needs enabling; a changed one is replaced (app data is kept).
  const steps = [
    ...(state && !current ? [["uninstall", pack.name]] : []),
    ...(current ? [] : [["install", out]]),
    ["enable", pack.name],
  ];
  for (const [i, step] of steps.entries()) {
    const r = kc(...step);
    if (r.status === 0) continue;
    kirocrewRefusal(pack, step, `${r.stdout}\n${r.stderr}`, steps.slice(i));
    return;
  }
  console.log(`  ${current ? "enabled" : state ? "reinstalled and enabled" : "installed and enabled"} app ${pack.name} (app data kept)`);
}

// The installed copy matches the build when every built file is there byte for byte and the
// copy has no other packaged files. The gateway adds its own runtime state beside them.
const KIROCREW_RUNTIME = new Set([".app_secret", "approved-grants.json", "installed.json", "data"]);
export function sameAppContent(built, installed, runtime = KIROCREW_RUNTIME) {
  if (!isDir(installed)) return false;
  const files = (root) => readdirSync(root, { recursive: true, withFileTypes: true })
    .filter((e) => e.isFile())
    .map((e) => relative(root, join(e.parentPath ?? e.path, e.name)))
    .filter((rel) => !runtime.has(rel.split(sep)[0]))
    .sort();
  const a = files(built), b = files(installed);
  if (a.length !== b.length || a.some((rel, i) => rel !== b[i])) return false;
  return a.every((rel) => readFileSync(join(built, rel)).equals(readFileSync(join(installed, rel))));
}

// Two refusals need the owner, not a retry: the gateway installs only for its verified local
// owner (a sandboxed agent is refused), and runs third-party app code only once trusted.
function kirocrewRefusal(pack, step, output, remaining) {
  const lines = output.split(/\r?\n/).filter((l) => l.trim() && !/^\s*(Ignoring |\d\d:\d\d:\d\d WARNING )/.test(l));
  const why = lines.filter((l) => /refused|error|failed|blocked|❌/i.test(l)).join(" ").replace(/\s+/g, " ").trim();
  const cmd = remaining.map((s) => `kirocrew app ${s.join(" ")}`).join(" && ");
  console.log(`  warning: kirocrew app ${step[0]} did not finish${why ? ` (${why})` : ""}`);
  if (/execution policy|third-party app|apps_trusted/i.test(why)) {
    console.log(`  trust ${pack.name} first: Settings -> Security -> Third-party apps, add "${pack.name}" (leave "Trust every third-party app" off)`);
  }
  console.log(`  then run it yourself from a terminal on this machine:\n    ${cmd}`);
  leftBehind.push({ app: `Kiro Crew (${pack.name})`, reason: `kirocrew app ${step[0]} did not finish`, finish: cmd });
}

// Parse basic SKILL.md frontmatter (name, description, whenToUse, invocation flags) with zero dependencies.
function parseSkillMeta(skillMd, fallbackName) {
  const text = readFileSync(skillMd, "utf8");
  const m = text.match(/^---\s*\r?\n([\s\S]*?)\r?\n---/);
  const fields = {};
  if (m) {
    const rawLines = m[1].split(/\r?\n/);
    for (let i = 0; i < rawLines.length; i++) {
      const kv = /^([A-Za-z0-9_-]+)\s*:\s*(.*)$/.exec(rawLines[i]);
      if (!kv) continue;
      const [, key, rest] = kv;
      const trimmed = rest.trim();
      if (/^[>|][-+]?$/.test(trimmed)) {
        const block = [];
        let indent = null;
        while (i + 1 < rawLines.length) {
          const next = rawLines[i + 1];
          if (/^\s*$/.test(next)) { block.push(""); i++; continue; }
          const lead = /^(\s+)/.exec(next)?.[1].length ?? 0;
          if (lead === 0) break;
          if (indent === null) indent = lead;
          if (lead < indent) break;
          block.push(next.slice(indent));
          i++;
        }
        fields[key] = (trimmed.startsWith(">") ? block.join(" ").replace(/\s+/g, " ") : block.join("\n")).trim();
      } else {
        fields[key] = trimmed.replace(/^["']|["']$/g, "");
      }
    }
  }
  const asBool = (v, def) => (v === undefined ? def : !/^(false|0|no|off)$/i.test(String(v).trim()));
  const disableModel = fields["disable-model-invocation"] !== undefined && /^(true|1|yes|on)$/i.test(String(fields["disable-model-invocation"]).trim());
  return {
    name: fields.name || fallbackName,
    description: fields.description || fallbackName,
    ...(fields.whenToUse || fields.when_to_use ? { whenToUse: fields.whenToUse || fields.when_to_use } : {}),
    invocation: {
      modelInvocable: !disableModel,
      userInvocable: asBool(fields["user-invocable"], true),
    },
  };
}

// DeepSeek Harness (dsh): zero-build ESM Cordis bundle registering a SkillProvider at
// BUNDLED_SKILL_RANK (600) so it works across all profiles (web, desktop, headless, sdk, acp).
const DSH_INDEX_JS = `import { readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = dirname(fileURLToPath(import.meta.url));
const META = JSON.parse(readFileSync(join(ROOT, "skills.json"), "utf8"));
const BUNDLED_SKILL_RANK = 600;
const FRONTMATTER = /^---\\s*\\r?\\n[\\s\\S]*?\\r?\\n---\\r?\\n?/;

const candidates = META.skills.map((skill) => {
  const dir = join(ROOT, skill.relDir);
  const file = join(dir, "SKILL.md");
  return {
    name: skill.name,
    description: skill.description,
    ...(skill.whenToUse ? { whenToUse: skill.whenToUse } : {}),
    invocation: skill.invocation,
    provider: META.provider,
    source: "bundled",
    path: file,
    resourceBase: { kind: "directory", path: dir },
    rank: BUNDLED_SKILL_RANK,
    locator: file,
  };
});

const provider = {
  name: META.provider,
  list: () => Promise.resolve(candidates),
  async get(candidate) {
    const raw = await readFile(candidate.locator, "utf8");
    return {
      name: candidate.name,
      description: candidate.description,
      ...(candidate.whenToUse ? { whenToUse: candidate.whenToUse } : {}),
      invocation: candidate.invocation,
      provider: candidate.provider,
      source: candidate.source,
      path: candidate.path,
      resourceBase: candidate.resourceBase,
      content: raw.replace(FRONTMATTER, ""),
    };
  },
};

export const name = META.pluginName;
export const inject = ["skills"];
export function apply(ctx) {
  ctx.skills.registerProvider(() => provider);
}
`;

export function dshBundlePackage(pack, hasHook) {
  const m = pack.manifest;
  const pkgName = dshBundleName(pack);
  return {
    name: pkgName,
    version: m.version,
    description: m.description,
    ...(m.license ? { license: m.license } : {}),
    type: "module",
    main: "./index.mjs",
    exports: {
      ".": "./index.mjs",
      ...(hasHook ? { "./hook": "./hook.mjs" } : {}),
      "./cordis.patch.yml": "./cordis.patch.yml",
      "./skills.json": "./skills.json",
      "./package.json": "./package.json",
    },
    engines: { dsh: ">=0.2.0 <0.3.0" },
    dsh: { bundle: { patch: "./cordis.patch.yml" } },
    peerDependencies: {
      "@deepseek-ai/cordis": "~4.1.0",
      "@deepseek-ai/dsh-skill": ">=0.2.0 <0.3.0",
    },
  };
}

function dshDeploy(pack, args) {
  const out = args.out ?? join(pack.dir, "dist", "dsh-plugin");
  const errors = lint(pack);
  if (errors.length) { console.error("dsh build aborted, lint failed:"); for (const e of errors) console.error("  - " + e); process.exit(1); }
  const pkgName = dshBundleName(pack);
  const hookSrc = pack.deploy.dshHook ? resolve(pack.dir, pack.deploy.dshHook) : null;
  if (hookSrc && !isFile(hookSrc)) throw new PackError(`dshHook missing: ${pack.deploy.dshHook}`);
  const hasHook = Boolean(hookSrc);
  console.log(`\ndsh bundle: ${tilde(out)}  (${pack.skills.length} skills, ${pkgName}@${pack.version}${hasHook ? ", +hook" : ""})`);
  const resources = agyResources(pack);
  const project = (file) => file === join(pack.dir, "AGENTS.md") ? join(out, resourceName(pack), "AGENTS.md") : projectResource(pack, file, join(out, "skills"), out);
  const skillsMeta = {
    provider: pack.name,
    pluginName: `${pack.name}-skills`,
    version: pack.version,
    skills: pack.skills.map((s) => ({ ...parseSkillMeta(join(s.src, "SKILL.md"), s.name), relDir: `skills/${s.name}` })),
  };
  const patchLines = [
    "- insert:",
    `    - id: ${pack.name}-skills`,
    `      name: '${pkgName}'`,
    ...(hasHook ? [`    - id: ${pack.name}-hook`, `      name: '${pkgName}/hook'`] : []),
    "",
  ].join("\n");
  const pkgBytes = Buffer.from(JSON.stringify(dshBundlePackage(pack, hasHook), null, 2) + "\n");
  const metaBytes = Buffer.from(JSON.stringify(skillsMeta, null, 2) + "\n");
  const patchBytes = Buffer.from(patchLines);
  const indexBytes = Buffer.from(DSH_INDEX_JS);
  const extra = [
    [join(out, "package.json"), pkgBytes],
    [join(out, "skills.json"), metaBytes],
    [join(out, "cordis.patch.yml"), patchBytes],
    [join(out, "index.mjs"), indexBytes],
    ...(hasHook ? [[join(out, "hook.mjs"), readFileSync(hookSrc)]] : []),
  ];
  if (args.dryRun) return;
  if (!projectionMatches(resources, project, [out], extra, pack)) {
    rmSync(out, { recursive: true, force: true });
    mkdirSync(join(out, "skills"), { recursive: true });
    for (const target of copyResources(resources, project, new Set(), pack)) mkdirSync(target, { recursive: true });
    for (const [file, bytes] of extra) writeFileSync(file, bytes);
  } else {
    console.log(`  dsh bundle ${pkgName} build is up to date`);
  }
  if (args.cmd !== "install") return;
  if (spawnSync("dsh", ["--version"], { stdio: "ignore" }).error) {
    console.log(`  dsh not on PATH; built only. Install: dsh plugin --profile <name> add ${out}`);
    return;
  }
  if (spawnSync("pnpm", ["--version"], { stdio: "ignore" }).error) {
    console.log(`  pnpm not on PATH (required by dsh plugin); built only. Install pnpm, then run: dsh plugin --profile <name> add ${out}`);
    return;
  }
  const existing = dshProfileDirs().map((p) => p.name).filter((n) => n !== "desktop");
  const profiles = args.dshProfiles?.length ? args.dshProfiles : (existing.length ? existing : ["headless", "web"]);
  for (const profile of profiles) {
    console.log(`  linking ${pkgName} into dsh profile "${profile}"`);
    const r = spawnSync("dsh", ["plugin", "--profile", profile, "add", out], { encoding: "utf8", stdio: "inherit" });
    if (r.status !== 0) {
      console.log(`  warning: dsh plugin add failed for profile "${profile}"; run manually:\n    dsh plugin --profile ${profile} add ${out}`);
    }
  }
}

// Qwen Code: native qwen-extension.json. Packs with flat skills/ and a root qwen-extension.json
// (like tkt) link directly from the checkout; bucketed packs (like grey-matter) stage a flat
// extension under dist/qwen-extension/ because Qwen v0.28.4 hardcodes depth-1 <extRoot>/skills/.
// Qwen's Windows shells other than Git Bash pass a quoted hook command to node with the quotes
// intact, so its hooks are declared inline as command + args, which Qwen starts without a shell.
function qwenHooks(pack) {
  const { hooks } = JSON.parse(readFileSync(resolve(pack.dir, pack.manifest.hooks), "utf8"));
  return JSON.parse(JSON.stringify(hooks), (key, value) => {
    if (value?.type !== "command") return value;
    const script = /^node "\$\{CLAUDE_PLUGIN_ROOT\}(\/[^"]+)"$/.exec(value.command)?.[1];
    if (!script) throw new PackError(`qwen hook command must be node "\${CLAUDE_PLUGIN_ROOT}/<script>": ${value.command}`);
    return { ...value, command: "node", args: ["${extensionPath}" + script] };
  });
}
export function qwenExtensionManifest(pack, { contextFileName } = {}) {
  const m = pack.manifest;
  return {
    name: m.name,
    displayName: m.displayName ?? m.name,
    version: m.version,
    description: m.description,
    ...(contextFileName ? { contextFileName } : {}),
    ...(m.hooks ? { hooks: qwenHooks(pack) } : {}),
  };
}

function qwenBridgeMarkdown(pack) {
  return [
    `<!-- Generated by deploy.mjs for Qwen Code extension naming (no bare aliases). -->`,
    `# Skill name resolution for \`${pack.name}\``,
    "",
    `Qwen Code registers extension skills strictly under \`<extension>:<skill>\` (with no bare aliases).`,
    `When a skill or guide references a bare skill name, invoke the matching \`<extension>:<skill>\` entry from \`<available_skills>\` (for example \`${pack.name}:<skill>\` or \`tkt:<skill>\`).`,
    "",
  ].join("\n");
}

function qwenDeploy(pack, args) {
  const nativeRoot = isFile(join(pack.dir, "qwen-extension.json")) && !args.out;
  const out = args.out ?? join(pack.dir, "dist", "qwen-extension");
  const errors = lint(pack);
  if (errors.length) { console.error("qwen build aborted, lint failed:"); for (const e of errors) console.error("  - " + e); process.exit(1); }
  const target = nativeRoot ? pack.dir : out;
  console.log(`\nqwen extension: ${tilde(target)}  (${pack.skills.length} skills, v${pack.version}${nativeRoot ? ", native root" : ""})`);
  if (!nativeRoot) {
    const resources = agyResources(pack);
    const project = (file) => file === join(pack.dir, "AGENTS.md") ? join(out, resourceName(pack), "AGENTS.md") : projectResource(pack, file, join(out, "skills"), out);
    const manifestPath = join(out, "qwen-extension.json");
    const qwenMdPath = join(out, "QWEN.md");
    const manifestBytes = Buffer.from(JSON.stringify(qwenExtensionManifest(pack, { contextFileName: "QWEN.md" }), null, 2) + "\n");
    const qwenMdBytes = Buffer.from(qwenBridgeMarkdown(pack));
    const extra = [[manifestPath, manifestBytes], [qwenMdPath, qwenMdBytes]];
    const hookFiles = pack.manifest.hooks ? pack.deploy.claudeFiles ?? [] : [];
    for (const rel of [...hookFiles, ...(pack.deploy.qwenRules ?? [])]) {
      const src = resolve(pack.dir, rel);
      if (!real(src).startsWith(real(pack.dir) + sep) || !isFile(src)) throw new PackError(`qwen extension file missing: ${rel}`);
      extra.push([join(out, rel), readFileSync(src)]);
    }
    if (!args.dryRun) {
      if (!projectionMatches(resources, project, [out], extra, pack)) {
        rmSync(out, { recursive: true, force: true });
        mkdirSync(join(out, "skills"), { recursive: true });
        for (const dir of copyResources(resources, project, new Set(), pack)) mkdirSync(dir, { recursive: true });
        for (const [file, bytes] of extra) {
          mkdirSync(dirname(file), { recursive: true });
          writeFileSync(file, bytes);
        }
      } else {
        console.log(`  qwen extension ${pack.name} build is up to date`);
      }
    }
  }
  if (args.dryRun || args.cmd !== "install") return;
  const meta = readJson(join(QWEN_HOME(), "extensions", pack.name, ".qwen-extension-install.json"));
  if (meta?.type === "link" && typeof meta.source === "string" && real(meta.source) === real(target)) {
    console.log(`  qwen extension ${pack.name} is already linked to ${tilde(target)}`);
    return;
  }
  if (spawnSync("qwen", ["--version"], { stdio: "ignore" }).error) {
    console.log(`  qwen not on PATH; built only. Install: qwen extensions link ${target}`);
    return;
  }
  const r = spawnSync("qwen", ["extensions", "link", target], { encoding: "utf8", stdio: "inherit" });
  if (r.status !== 0) {
    console.log(`  warning: qwen extensions link did not finish; run manually:\n    qwen extensions link ${target}`);
  }
}

// Manifests agree with disk, with each other, and with the latest release tag.
function doCheck(pack, args) {
  const problems = [...lint(pack), ...inspectPortfolio(pack, args).findings];
  // Coverage: every SKILL.md under skills/ (up to two levels) is one the manifest loads.
  const loaded = new Set(pack.skills.map((s) => resolve(s.src)));
  const walk = (d, depth) => {
    if (!isDir(d) || depth > 2) return;
    for (const n of readdirSync(d)) {
      const p = join(d, n);
      if (isFile(join(p, "SKILL.md"))) {
        if (!loaded.has(resolve(p))) {
          const parent = "./" + relative(pack.dir, d).split(sep).join("/");
          const msg = `plugin.json skills is missing "${parent}" (its skills would not load)`;
          if (!problems.includes(msg)) problems.push(msg);
        }
      } else walk(p, depth + 1);
    }
  };
  walk(join(pack.dir, "skills"), 1);
  for (const l of pack.listed) {
    const d = resolve(pack.dir, l);
    if (!pack.skills.some((s) => s.src === d || dirname(s.src) === d)) problems.push(`plugin.json skills lists "${l}", which holds no skills`);
  }
  // Version: not behind the latest vX.Y.Z tag (plugins cache by version).
  const semver = (v) => (/^v?(\d+)\.(\d+)\.(\d+)$/.exec(v ?? "") || []).slice(1).map(Number);
  const behind = (a, b) => { for (let i = 0; i < 3; i++) if (a[i] !== b[i]) return a[i] < b[i]; return false; };
  const v = semver(pack.version);
  if (v.length !== 3) problems.push(`plugin.json version "${pack.version}" is not X.Y.Z`);
  else {
    const tags = (spawnSync("git", ["tag", "--list", "v*"], { cwd: pack.dir, encoding: "utf8" }).stdout || "").split(/\r?\n/);
    const latest = tags.map((t) => ({ t, v: semver(t) })).filter((x) => x.v.length === 3)
      .reduce((a, b) => (!a || behind(a.v, b.v) ? b : a), null);
    if (latest && behind(v, latest.v)) problems.push(`plugin.json version ${pack.version} is behind the latest tag ${latest.t} (installed users would not update)`);
  }
  // Claude marketplace: lists this pack at the repo root, version kept only in plugin.json.
  const claudeMarket = readJson(join(pack.dir, ".claude-plugin", "marketplace.json"));
  if (claudeMarket) {
    const e = claudeMarket.plugins?.find((p) => p.name === pack.name);
    if (!e) problems.push(`marketplace.json has no entry for plugin "${pack.name}"`);
    else {
      if (e.source !== "./") problems.push(`marketplace.json entry "${pack.name}" source is ${JSON.stringify(e.source)}, expected "./"`);
      if ("version" in e) problems.push(`marketplace.json entry "${pack.name}" sets version; keep it only in plugin.json`);
      // Claude binds dependencies from plugin.json; ZCode resolves only the entry copy, so the
      // two sets must agree (proposal 23, prior-art finding 1).
      const depId = (d) => typeof d === "string" ? d : `${d?.name}@${d?.marketplace ?? ""}`;
      const depSet = (d) => [...(d ?? [])].map(depId).sort().join(",");
      if (depSet(e.dependencies) !== depSet(pack.manifest.dependencies))
        problems.push(`marketplace.json entry "${pack.name}" dependencies [${depSet(e.dependencies)}] differ from plugin.json [${depSet(pack.manifest.dependencies)}]; declare the same set in both`);
    }
  }
  // Codex: same identity and version; its marketplace points at the repo root.
  const codex = readJson(join(pack.dir, ".codex-plugin", "plugin.json"));
  if (codex) {
    if (codex.name !== pack.name || codex.version !== pack.version) problems.push("Codex and Claude plugin identities/versions differ");
    if (codex.skills !== "./skills/") problems.push("Codex skills must point at ./skills/");
    const e = readJson(join(pack.dir, ".agents", "plugins", "marketplace.json"))?.plugins?.find((p) => p.name === codex.name);
    if (e?.source?.path !== "./" || e?.source?.source !== "local") problems.push("Codex marketplace must point at the repository root");
    if (e?.policy?.installation !== "AVAILABLE" || e?.policy?.authentication !== "ON_INSTALL") problems.push("Codex marketplace installation/authentication policy missing");
  }
  // Native warnings fail checks; catalog warnings also fail when explicitly requested.
  for (const t of args.static ? [] : [pack.manifestPath, claudeMarket && join(pack.dir, ".claude-plugin", "marketplace.json")].filter(Boolean)) {
    const r = spawnSync("claude", ["plugin", "validate", t, "--strict", ...(args.profile && t === pack.manifestPath ? ["--profile", args.profile] : [])], { cwd: pack.dir, encoding: "utf8" });
    if (r.error?.code === "ENOENT") { console.log("(claude not on PATH: skipped `claude plugin validate`)"); break; }
    if (r.status !== 0) problems.push(`claude plugin validate ${relative(pack.dir, t)} failed:\n${r.stdout}${r.stderr}`);
  }
  try {
    const resources = agyResources(pack);
    const totalBytes = resources.reduce((sum, file) => sum + statSync(file).size, 0);
    const budget = Number(pack.deploy.maxPackageBytes) > 0 ? Number(pack.deploy.maxPackageBytes) : 5 * 1024 * 1024;
    console.log(`package resources: ${resources.length} files, ${(totalBytes / (1024 * 1024)).toFixed(2)} MB (budget ${(budget / (1024 * 1024)).toFixed(2)} MB)`);
    if (totalBytes > budget) {
      problems.push(`package resources total ${(totalBytes / (1024 * 1024)).toFixed(2)} MB, over ${(budget / (1024 * 1024)).toFixed(2)} MB budget`);
    }
  } catch (err) {
    if (err instanceof PackError) {
      if (!problems.length) problems.push(err.message);
    } else {
      throw err;
    }
  }
  if (problems.length) {
    console.error(`plugin-manifest check FAILED (${problems.length}):`);
    for (const p of problems) console.error("  - " + p);
    process.exit(1);
  }
  console.log(`plugin-manifest check OK: ${pack.name} v${pack.version}, ${pack.skills.length} skills from ${pack.dirs.filter(isDir).length} dirs.`);
}

// What is in every skill root here, who owns it, and what each harness ends up seeing.
function installedResourceFindings(root, manifest) {
  const findings = [];
  const paths = manifest.installed.map((name) => join(root, name)).filter((path) => isDir(path) && !lstatSync(path).isSymbolicLink());
  if (manifest.resources) {
    if (manifest.resources !== resourceName({ name: manifest.pack })) return [`${tilde(root)}: invalid owned resource directory`];
    const shared = join(root, manifest.resources);
    if (!isDir(shared) || lstatSync(shared).isSymbolicLink()) findings.push(`${tilde(shared)}: installed resource directory missing or linked`);
    else paths.push(shared);
  }
  for (const path of paths) for (const entry of readdirSync(path, { recursive: true, withFileTypes: true })) {
    if (!entry.isFile() || !entry.name.endsWith(".md")) continue;
    const file = join(entry.parentPath, entry.name);
    markdownResources(readFileSync(file, "utf8"), (target) => {
      const at = resolve(dirname(file), target);
      const rel = relative(root, at);
      if (rel === ".." || rel.startsWith(".." + sep)) findings.push(`${tilde(file)}: installed resource escapes root: ${target}`);
      else if (!exists(at)) findings.push(`${tilde(file)}: installed resource missing: ${target}`);
      else if (real(at) !== real(root) && !real(at).startsWith(real(root) + sep)) findings.push(`${tilde(file)}: installed resource escapes root: ${target}`);
    });
  }
  return findings;
}

function doAudit(pack, args) {
  const harnesses = HARNESSES();
  const agyCliSkills = join(HOME, ".gemini", "antigravity-cli", "skills");
  const agySkip = antigravityBlock();
  const roots = uniqReal([
    ...knownRoots({ roots: [] }),
    ...(agySkip ? [] : [agyCliSkills, resolve(".gemini", "skills")]),
    ...[".agents", ".claude", ".codex", ".opencode", ".kiro", ".zcode", ".kimi-code", ".dsh", ".qwen"].map((d) => resolve(d, "skills")),
  ].filter(isDir));
  const portfolio = inspectPortfolio(pack, args);
  const findings = [...portfolio.findings];
  const notices = [...portfolio.notices];
  const inventory = [];
  const contents = new Map(); // root -> Map(name -> [packs])
  for (const root of roots.filter(isDir)) {
    const owners = new Map();
    for (const f of readdirSync(root).filter((f) => /^\.installed-by-.+\.json$/.test(f))) {
      const p = f.slice(".installed-by-".length, -".json".length);
      const manifest = readJson(join(root, f));
      for (const n of manifest?.installed ?? []) owners.set(n, [...(owners.get(n) ?? []), p]);
      if (manifest?.installed) findings.push(...installedResourceFindings(root, manifest));
    }
    const names = readdirSync(root).filter((n) => !n.startsWith("."));
    contents.set(root, new Map(names.map((n) => [n, owners.get(n) ?? []])));
    const unowned = names.filter((n) => !owners.has(n) && !portfolio.legacy?.entries.some((e) => {
      const declaredRoot = portfolio.legacy.root.replace(/^~(?=\/)/, HOME);
      return real(root) === real(declaredRoot) && e.name === n && e.disposition === "keep-user-managed" && treeHash(join(root, n)) === e.treeSha256;
    }));
    const retained = names.filter((n) => !owners.has(n) && !unowned.includes(n));
    if (retained.length) notices.push(`${tilde(root)}: ${retained.length} retained user-managed directories (not installer-owned)`);
    if (unowned.length) findings.push(`${tilde(root)}: ${unowned.length} unowned: ${unowned.join(" ")}`);
    for (const [n, ps] of owners) if (ps.length > 1) findings.push(`${tilde(root)}: "${n}" claimed by ${ps.join(", ")}`);
  }
  const pluginSkills = { claude: new Map(), codex: new Map(), zcode: new Map(), dsh: new Map(), qwen: new Map(), antigravity: new Map() };
  const addPlugin = (harness, id, at, manifest) => {
    if (!manifest) { findings.push(`${harness} plugin ${id}: installed manifest missing at ${at}`); return; }
    const names = discoverPluginSkills(at, manifest);
    for (const n of names) pluginSkills[harness].set(n, [...(pluginSkills[harness].get(n) ?? []), `plugin ${id}`]);
    const expected = portfolio.packs.find((p) => p.name === manifest.name && p.skills);
    if (expected) {
      const missing = expected.skills.map((s) => s.name).filter((n) => !names.includes(n));
      const extra = names.filter((n) => !expected.skills.some((s) => s.name === n));
      if (missing.length || extra.length) findings.push(`${harness} plugin ${id}: source mismatch (missing: ${missing.join(", ")}; extra: ${extra.join(", ")})`);
    }
    inventory.push({ harness, id, path: at, skills: names });
  };
  const claudeCache = process.env.CLAUDE_CODE_PLUGIN_CACHE_DIR || join(HOME, ".claude", "plugins");
  if (Object.keys(readJson(join(claudeCache, "installed_plugins.json"))?.plugins ?? {}).length) {
    try {
      for (const installed of claudeInventory().filter((row) => row.enabled)) {
        const at = installed.readFromFolder || installed.installPath;
        if (typeof at === "string" && at) {
          const expected = portfolio.packs.find((pack) => !pack.inventoryOnly && installed.id.startsWith(`${pack.name}@`));
          if (expected && !installed.readFromFolder) findings.push(`claude plugin ${installed.id}: local source selection unverified (no readFromFolder); update Claude/register the local marketplace`);
          if (installed.readFromFolder && expected && real(at) !== real(expected.dir)) findings.push(`claude plugin ${installed.id}: active folder differs from the registered checkout`);
          addPlugin("claude", installed.id, at, readJson(join(at, ".claude-plugin", "plugin.json")));
        }
        else if (!(typeof installed.id === "string" && installed.id.endsWith("@builtin"))) {
          findings.push(`claude plugin ${installed.id}: active source path missing`);
        }
      }
    } catch (error) { findings.push(error.message); }
  }
  if (isFile(join(CODEX_HOME(), "config.toml"))) {
    const r = spawnSync("codex", ["plugin", "list", "--json"], { encoding: "utf8" });
    if (r.error || r.status !== 0) findings.push(`codex installed inventory unavailable: ${r.error?.message ?? r.stderr}`);
    else {
      const listed = JSON.parse(r.stdout);
      for (const installed of listed.installed.filter((p) => p.enabled)) {
        const at = installed.installedPath || join(CODEX_HOME(), "plugins", "cache", installed.marketplaceName, installed.name, installed.version);
        const portable = readJson(join(at, "plugin.json"));
        const overlay = portable?.extensions?.["com.openai"];
        const manifest = overlay ? { ...portable, ...overlay } : readJson(join(at, ".codex-plugin", "plugin.json")) ?? portable;
        addPlugin("codex", installed.pluginId, at, manifest);
      }
    }
  }
  // ZCode has no list CLI, so the inventory is file-based: explicitly enabled entries only
  // (built-in plugins carry no entry), newest cached version dir (older dirs linger).
  {
    const enabled = readJson(join(ZCODE_HOME(), "cli", "config.json"))?.plugins?.enabledPlugins ?? {};
    const cache = join(ZCODE_HOME(), "cli", "plugins", "cache");
    for (const [id, on] of Object.entries(enabled)) {
      if (on !== true) continue;
      const [name, market] = id.split("@");
      const base = join(cache, market, name);
      if (!isDir(base)) { findings.push(`zcode plugin ${id}: cache missing at ${base}`); continue; }
      const versions = readdirSync(base).filter((v) => !v.startsWith(".")).sort(versionDesc);
      const at = join(base, versions[0]);
      const manifest = readJson(join(at, ".zcode-plugin", "plugin.json")) ?? readJson(join(at, ".claude-plugin", "plugin.json")) ?? readJson(join(at, ".codex-plugin", "plugin.json"));
      addPlugin("zcode", id, at, manifest);
    }
  }
  // DSH: inspect installed Cordis bundles across profiles (deduped by package name so
  // installing the same bundle into headless + web is one plugin, not a duplicate).
  {
    const seenDsh = new Set();
    for (const p of dshProfileDirs()) {
      const bundles = readJson(join(p.dir, "package.json"))?.dsh?.profile?.bundles ?? [];
      for (const pkg of Array.isArray(bundles) ? bundles : []) {
        if (seenDsh.has(pkg)) continue;
        const at = join(p.dir, "node_modules", ...pkg.split("/"));
        const meta = readJson(join(at, "skills.json"));
        if (!meta?.skills) continue;
        seenDsh.add(pkg);
        addPlugin("dsh", pkg, real(at), { name: meta.provider, skills: ["./skills"] });
      }
    }
  }
  // Qwen Code: inspect enabled extensions under $QWEN_HOME/extensions/.
  {
    const extRoot = join(QWEN_HOME(), "extensions");
    const store = readJson(join(QWEN_HOME(), "extension-store", "state.json"));
    const enablement = readJson(join(extRoot, "extension-enablement.json"));
    if (isDir(extRoot)) {
      for (const name of readdirSync(extRoot).filter((n) => !n.startsWith(".") && isDir(join(extRoot, n))).sort()) {
        const entry = store?.extensions ? Object.values(store.extensions).find((e) => e?.name === name) : null;
        if (entry?.defaultActivation === "disabled") continue;
        if (enablement?.[name]?.overrides?.some((o) => o === "!*" || o === "!**")) continue;
        const at = qwenExtensionDir(name);
        const manifest = readJson(join(at, "qwen-extension.json"));
        if (manifest) addPlugin("qwen", name, real(at), { ...manifest, skills: ["./skills"] });
      }
    }
  }
  // Antigravity: installed CLI client discovers both ~/.gemini/config/plugins/* and ~/.gemini/antigravity-cli/skills.
  if (agySkip) notices.push("Antigravity skipped: " + agySkip);
  else {
    const agyPluginsDir = join(HOME, ".gemini", "config", "plugins");
    if (isDir(agyPluginsDir)) {
      for (const name of readdirSync(agyPluginsDir).filter((n) => !n.startsWith(".") && isDir(join(agyPluginsDir, n))).sort()) {
        const at = join(agyPluginsDir, name);
        const manifest = readJson(join(at, "plugin.json"));
        if (manifest) addPlugin("antigravity", name, real(at), manifest);
      }
    }
  }
  const auditHarnesses = [
    ...harnesses,
    ...agySkip ? [] : [{ id: "antigravity", home: join(HOME, ".gemini"), reads: [{ root: agyCliSkills }], project: [".gemini"] }],
  ];
  for (const h of auditHarnesses.filter((h) => isDir(h.home))) {
    const seen = new Map(pluginSkills[h.id] ?? []);
    const rootsRead = uniqReal([...h.reads.map((x) => x.root), ...roots.filter((r) => readersOf(r, [h]).length)].filter(isDir));
    for (const r of rootsRead) for (const n of contents.get(r)?.keys() ?? []) seen.set(n, [...(seen.get(n) ?? []), tilde(r)]);
    const dupes = [...seen].filter(([, src]) => src.length > 1);
    if (dupes.length) findings.push(`${h.id} sees ${dupes.length} skill(s) twice: ${dupes.map(([n, s]) => `${n} (${s.join(" + ")})`).join("; ")}`);
  }
  if (args.json) {
    console.log(JSON.stringify({ status: findings.length ? "fail" : "pass", metrics: { plugins: inventory.length, packs: portfolio.packs.length }, inventory, findings, notices, errors: [] }, null, 2));
    if (args.strict && findings.length) process.exit(1);
    return;
  }
  for (const n of notices) console.log(`note: ${n}`);
  for (const p of inventory) console.log(`${p.harness} ${p.id}: ${p.skills.length} cached skills at ${p.path}`);
  if (!findings.length) console.log("audit: clean (every directory owned or explicitly retained, no harness sees a skill twice)");
  else { console.log(`audit: ${findings.length} finding(s)`); for (const f of findings) console.log("  - " + f); }
  if (args.strict && findings.length) process.exit(1);
}

function discoverPluginSkills(dir, manifest) {
  const names = [];
  const visited = new Set();
  const walk = (at) => {
    if (!isDir(at) || visited.has(real(at))) return;
    visited.add(real(at));
    if (isFile(join(at, "SKILL.md"))) { names.push(frontmatterName(join(at, "SKILL.md")) ?? basename(at)); return; }
    for (const name of readdirSync(at).filter((n) => !n.startsWith("."))) walk(join(at, name));
  };
  for (const rel of [].concat(manifest.skills ?? ["./skills"])) {
    const at = resolve(dir, rel);
    if (relative(dir, at).startsWith("..") || relative(dir, at).startsWith(sep)) throw new Error(`plugin skill path escapes package: ${rel}`);
    walk(at);
  }
  return names;
}

// Newest-first order for plugin cache version directories (X.Y.Z, non-numeric sorts last).
function versionDesc(a, b) {
  const tuple = (v) => (/^(\d+)\.(\d+)\.(\d+)$/.exec(v ?? "") || []).slice(1).map(Number);
  for (let i = 0; i < 3; i++) if (tuple(b)[i] !== tuple(a)[i]) return (tuple(b)[i] ?? -1) - (tuple(a)[i] ?? -1);
  return 0;
}

function treeHash(dir) {
  const entries = [];
  const walk = (at) => {
    for (const n of readdirSync(at)) {
      const p = join(at, n);
      if (isDir(p)) walk(p);
      else if (isFile(p)) entries.push(p);
    }
  };
  walk(dir);
  const hash = createHash("sha256");
  for (const p of entries.sort()) hash.update(relative(dir, p).split(sep).join("/")).update("\0").update(readFileSync(p)).update("\0");
  return hash.digest("hex");
}

function inspectPortfolio(pack, args) {
  const at = args.portfolio ?? join(pack.dir, "skill-packs.json");
  const config = readJson(at);
  if (!config) {
    if (args.portfolio) throw new Error(`cannot read portfolio ${at}`);
    return { packs: [pack], findings: [], notices: [] };
  }
  const packs = [], findings = [], notices = [], names = new Map();
  for (const entry of config.packs) {
    const dir = resolve(dirname(at), entry.path);
    if (!isDir(dir)) {
      if (!entry.optional) findings.push(`portfolio ${entry.name}: registered path missing (${dir})`);
      continue;
    }
    const item = entry.skillRoots ? { name: entry.name, dir, skills: entry.skillRoots.flatMap((rel) => discoverPluginSkills(dir, { skills: [rel] }).map((name) => ({ name }))) } : loadPack(dir);
    item.inventoryOnly = entry.inventoryOnly ?? false;
    packs.push(item);
    for (const skill of item.skills) names.set(skill.name, [...(names.get(skill.name) ?? []), { pack: item.name, inventoryOnly: entry.inventoryOnly ?? false }]);
    if (entry.engine) {
      const engine = join(dir, entry.engine);
      if (!isFile(engine) || !readFileSync(engine).equals(readFileSync(fileURLToPath(import.meta.url)))) {
        const repair = entry.engine.replace(/\\/g, "/") === "tools/deploy.mjs"
          ? `; repair with: node scripts/sync-release-tools.mjs --target "${dir}" --deployer --write`
          : "";
        findings.push(`portfolio ${entry.name}: vendored deployer drift at ${engine}${repair}`);
      }
    }
  }
  for (const [name, owners] of names) if (owners.length > 1) {
    const active = owners.filter((p) => !p.inventoryOnly);
    (active.length > 1 ? findings : notices).push(`cross-pack ${active.length > 1 ? "collision" : "overlap (inventory-only)"}: ${name} (${owners.map((p) => p.pack).join(", ")})`);
  }
  return { packs, findings, notices, legacy: config.legacyInventory && readJson(resolve(dirname(at), config.legacyInventory)) };
}

// --- Main --------------------------------------------------------------------------------
function parseArgs(argv) {
  const args = { cmd: "install", sub: null, dryRun: false, force: false, link: false, allowDual: false,
    noAgy: false, noKirocrew: false, noDsh: false, noQwen: false, strict: false, static: false, json: false,
    profile: null, dshProfiles: [], portfolio: null, roots: [], pack: resolve(dirname(fileURLToPath(import.meta.url)), ".."), out: null };
  const rest = argv.slice(2);
  for (let i = 0; i < rest.length; i++) {
    const a = rest[i];
    if (["install", "list", "uninstall", "check", "audit", "agy", "kirocrew", "dsh", "qwen"].includes(a) && args.cmd === "install" && !args.sub) args.cmd = a;
    else if (["agy", "kirocrew", "dsh", "qwen"].includes(args.cmd) && (a === "build" || a === "install")) args.sub = a;
    else if (a === "--dry-run") args.dryRun = true;
    else if (a === "--force") args.force = true;
    else if (a === "--link") args.link = true;
    else if (a === "--allow-dual") args.allowDual = true;
    else if (a === "--no-agy") args.noAgy = true;
    else if (a === "--no-kirocrew") args.noKirocrew = true;
    else if (a === "--no-dsh") args.noDsh = true;
    else if (a === "--no-qwen") args.noQwen = true;
    else if (a === "--strict") args.strict = true;
    else if (a === "--static") args.static = true;
    else if (a === "--profile") {
      const val = rest[++i];
      if (args.cmd === "dsh") {
        if (!val) { console.error("--profile requires a dsh profile name"); process.exit(2); }
        args.dshProfiles.push(val);
      } else {
        if (val !== "directory") { console.error("--profile requires directory"); process.exit(2); }
        args.profile = "directory";
      }
    }
    else if (a === "--json") args.json = true;
    else if (a === "--portfolio") args.portfolio = resolve(rest[++i]);
    else if (a === "--project") args.roots.push(resolve(process.cwd(), ".agents", "skills"));
    else if (a === "--root") args.roots.push(resolve(rest[++i]));
    else if (a === "--pack") args.pack = resolve(rest[++i]);
    else if (a === "--out") args.out = resolve(rest[++i]);
    else if (a === "--version") { console.log(DEPLOY_VERSION); process.exit(0); }
    else { console.error(`unknown argument: ${a}`); process.exit(2); }
  }
  if (args.profile && args.cmd !== "check") { console.error("--profile is only supported by check"); process.exit(2); }
  if (args.static && (args.cmd !== "check" || args.profile)) { console.error("--static is only supported by check without --profile"); process.exit(2); }
  return args;
}

function warnHookSetup(pack) {
  if (pack.name !== "grey-matter" || !isFile(join(pack.dir, ".githooks/pre-push"))) return;
  const git = (...args) => spawnSync("git", ["-C", pack.dir, ...args], { encoding: "utf8", windowsHide: true });
  const root = git("rev-parse", "--show-toplevel");
  if (root.status !== 0 || real(root.stdout.trim()) !== real(pack.dir)) return;
  const hooks = git("config", "--path", "--get", "core.hooksPath");
  if (hooks.status !== 0 && hooks.status !== 1) return;
  if (hooks.status === 0 && real(resolve(pack.dir, hooks.stdout.trim())) === real(join(pack.dir, ".githooks"))) return;
  console.warn("warning: grey-matter's tracked pre-push hook is not selected; opt in with: git config core.hooksPath .githooks");
}

if (process.argv[1] && real(fileURLToPath(import.meta.url)) === real(process.argv[1])) {
  const args = parseArgs(process.argv);
  for (const target of [...args.roots, args.out].filter(Boolean)) {
    if (resolve(target).split(sep).some(name => name.toLowerCase() === ".gemini")) {
      const reason = antigravityBlock();
      if (reason) throw new PackError("Antigravity destination blocked: " + reason);
    }
  }
  const pack = loadPack(args.pack);
  if (!args.roots.length && ["install", "list"].includes(args.cmd)) warnHookSetup(pack);
  if (args.cmd === "install" && !args.roots.length) skipNotInUse(args);
  if (args.cmd === "list") doList(pack, args);
  else if (args.cmd === "uninstall") doUninstall(pack, args);
  else if (args.cmd === "check") doCheck(pack, args);
  else if (args.cmd === "audit") doAudit(pack, args);
  else if (args.cmd === "agy") agyDeploy(pack, { ...args, cmd: args.sub ?? "build" });
  else if (args.cmd === "kirocrew") kirocrewDeploy(pack, { ...args, cmd: args.sub ?? "build" });
  else if (args.cmd === "dsh") dshDeploy(pack, { ...args, cmd: args.sub ?? "build" });
  else if (args.cmd === "qwen") qwenDeploy(pack, { ...args, cmd: args.sub ?? "build" });
  else if (args.portfolio) {
    const portfolio = inspectPortfolio(pack, args);
    if (portfolio.findings.length) {
      console.error(JSON.stringify({ status: "fail", metrics: { packs: portfolio.packs.length }, errors: portfolio.findings }));
      process.exit(1);
    }
    const active = portfolio.packs.filter((p) => !p.inventoryOnly);
    try {
      for (const item of active) preflightInstall(item, args);
      for (const item of active) doInstall(item, { ...args, portfolio: null, preflighted: true });
    } finally { printLeftBehind(); }
  } else {
    try { doInstall(pack, args); } finally { printLeftBehind(); }
  }
}

# Plugin and deployment maintenance

Read before installing or refreshing the CLI/workflow pack, auditing harness roots,
changing plugins or diagnosing marketplace/cache ownership. Release version
changes still follow [release guidance](../releasing.md). One skill loads once
per harness.

Prepared under ticket 245 and activated by ticket 246. The extracted source
now lives here; AGENTS.md keeps operational rules and conditional read pointers.

<a id="rule-07"></a>

### Deploy (run after pulling or making changes)

```bash
bash tools/install-local.sh  # when Rust code changed: build + install to ~/.local/bin
node tools/deploy.mjs        # once after skill/guidance/plugin changes
```

`install-local.sh` builds the release binary, installs it to `<root>/bin`
(default `$HOME/.local`; override with `--root DIR`), and fails loudly when the
installed `--version` hash does not match HEAD. Prefer it over bare
`cargo install --path .` on machines where a version manager (mise, rustup
shims) owns `CARGO_HOME`: there the binary lands inside a toolchain-managed
directory that upgrades and prunes can wipe. Keep `<root>/bin` on PATH; the
script prints a reminder when it is not, or when PATH resolves `tkt` to a
shadowing copy.

`node tools/deploy.mjs` verifies Claude reads this checkout directly and refreshes the
enabled Codex plugin, then packages Antigravity when `~/.gemini` exists on an eligible personal machine. `bash tools/deploy-skills.sh` is a compatibility
entry point to the same command; run either once after skill or guidance changes.
The engine is vendored from grey-matter's `scripts/deploy.mjs`; change harness behavior
there and copy it here. Pack-specific forbidden skill references live in
`.claude-plugin/plugin.json` under `metadata.deploy.forbidRefs`.

Never run Antigravity on work computers. The owner sets personal eligibility in
`~/.config/grey-matter/antigravity.json` with exactly the fields `classification`
(`personal`) and `binding` (the local digest returned by the `machineBinding`
export of `tools/deploy.mjs`). Keep it outside Git and profile sync. A work
classification or sibling `antigravity.work` file overrides personal eligibility.
Missing or mismatched local policy skips the optional target. Required native
verification remains blocked. Restore only owned package bytes on rollback and
retain both policy-aware tools. Ticket eligibility never authorizes a host.

The harness table chooses roots so each harness sees a skill once, including installed
plugins. Only manifest-owned copies are pruned. Use `--dry-run`, `list`, `audit`, and
`check` to inspect deployment. `check` rejects native manifest/content warnings;
`check --profile directory` also rejects catalog blockers and warnings. Native checks
are skipped with a message when Claude is absent. Run `check` before installation;
the install command checks skill lint and ownership. `--allow-dual` is an explicit duplicate override.
Routine tooling tests use `check --static`, which checks repository manifests without
the installed Claude validator. The blocking `tools/deploy-validation.test.mjs` uses
a fake native tool to verify static validation, byte preservation and rejection of
invalid manifests. Hook/config and legacy-migration safety fixtures remain in
`tools/release-tools.test.mjs`. Run `node --test tools/deploy-native.test.mjs`
only for explicitly requested installed-Claude compatibility evidence; it is not
imported by the mandatory tooling gate. Default deployment `check` retains native validation.
Codex must use this checkout as its local marketplace. A plugin refresh failure stops
deployment before existing skill copies are removed. Start a new chat after refresh.


<a id="rule-09"></a>

### Claude Code plugin (keep it current)

The Claude and Antigravity SessionStart handlers share a scoped snapshot helper.
Both run only read commands and omit the snapshot on failure. A successful
diagnostic marks the affected section incomplete without injecting stderr.
Antigravity skips ambiguous multi-project launches. The snapshot does not
authorize a claim. Recheck eligibility using the intended identity and context.
Declare private dependencies in both `metadata.deploy.claudeFiles` and
`metadata.deploy.agyHooks.files`. Codex explicitly selects no hooks.

tkt is also a Claude Code plugin: `.claude-plugin/plugin.json` (which explicitly declares `"skills": ["./skills"]`) and `.claude-plugin/marketplace.json`. grey-matter's plugin depends on it as
`tkt@tkt` (this marketplace), so keep the plugin and marketplace name `tkt`.

#### Manifest single-sourcing and root `plugin.json` reader audit (#287)

Root `plugin.json` was removed after auditing every reader in the repository and harness stack:

- **Claude Code & ZCode:** read `.claude-plugin/plugin.json` and `.claude-plugin/marketplace.json`.
- **Codex:** reads `.codex-plugin/plugin.json` and `.agents/plugins/marketplace.json`.
- **Kimi Work:** reads `.kimi-plugin/kimi.plugin.json` (packaged by `tools/build-kimi-plugin.mjs`).
- **Qwen Code:** reads `qwen-extension.json`. Keep its `contextFileName` set to `QWEN.md`: when it is missing or empty, Qwen loads the root `AGENTS.md` (this contributor guide) into every user's sessions. It repeats the hooks from `.claude-plugin/claude-hooks.json` as `command` plus `args`, because Qwen's shell form fails on Windows outside Git Bash; change both together (a test compares them).
- **Antigravity (`agy`) & DSH:** `tools/deploy.mjs` generates `dist/agy-plugin/plugin.json` and `dist/dsh-plugin/package.json` from `.claude-plugin/plugin.json`; neither reads a root `plugin.json`.
- **Release & version authority:** `Cargo.toml` is the single version authority. `tests/plugin_manifests.rs` and `tools/release-tools.test.mjs` (`inspectVersions`) fail if any retained manifest drifts from `Cargo.toml` or if a competing root `plugin.json` returns, and `tools/release-artifacts.mjs` stamps every packaged host bundle manifest from the release authority version.

When a change touches skills or
the CLI surface the skills describe:

- **New or changed skill under `skills/`:** no manifest edit. The plugin picks it up as is.
- **Existing cached Claude installs need a version bump.** New installs from a
  main-backed marketplace can receive current main; version fields do not snapshot
  source. Stable/pinned delivery follows the [release contract](../releasing.md).
  Local preparation updates Cargo/lock and all plugin manifests from one approved version.
  `tests/plugin_manifests.rs` fails the gate if any drift from `Cargo.toml`. Never
  hand-edit `version` outside a release.
- **Refresh this machine's install** as part of Deploy. Use a marketplace added from the
  local checkout (`claude plugin marketplace add <path-to-tkt>`, once). Deploy verifies
  the enabled CLI row's `readFromFolder` and `folderVersion` match this checkout; update
  Claude/register the correct marketplace if that observation fails. Current Claude
  loads the folder directly, so reload plugins or start a new session after edits.
  Audit uses that active folder rather than a historical cache. For a GitHub
  install, run `claude plugin marketplace update tkt`, then `claude plugin update tkt@tkt`
  (cached updates depend on the manifest version; new default-ref installs can
  receive unreleased files).
- **One install path per harness (guarded).** A skill must never load twice in one harness.
  With the plugin installed, `tools/deploy.mjs` skips every root Claude Code reads (any
  `.claude/skills`, and a project `.agents/skills`). It also removes copies it put there
  earlier and never touches foreign dirs. `--allow-dual` overrides this; don't use it in a
  normal deploy. Any new deploy path, or a new harness root that Claude Code reads, must keep
  this guard (`tests/deploy_skills.rs` covers it).
- **Check a manifest or skill change** with `claude plugin validate .claude-plugin/plugin.json --strict`
  and `claude --plugin-dir . plugin details tkt` (lists the skills, no model call).

All three gate checks must pass with zero warnings before presenting work as done.

## Kimi Work plugin

`node tools/deploy.mjs` does not build, register or install the Kimi package. Build it
explicitly with `node tools/build-kimi-plugin.mjs`, which writes `dist/kimi-plugin/`
with the four skills, linked resources, localization and icon. The package is
skill-only: no hooks, MCP servers, generated commands, setup script or grey-matter
dependency. Install the `tkt` CLI and Git separately.

Use Kimi's plugin-builder tools for native validation and personal registration:

```sh
python3 /path/to/plugin-builder/scripts/validate_plugin.py dist/kimi-plugin
bash /path/to/plugin-builder/scripts/register_personal.sh dist/kimi-plugin   # macOS/Linux
python /path/to/plugin-builder/scripts/register_personal.py dist/kimi-plugin # Windows
```

On Windows the bash variant aborts with `Error: the kimi-daimon at
DAIMON_RUNTIME_BINARY_PATH is not executable: ...\kimi-daimon.cmd` — its
executability test rejects the `.cmd` launcher under Git Bash (observed
2026-11-08). Use the Python variant there; it registers identically.

Run registration inside a Kimi session. It uses the client-provided daemon, scans
rights, requires error-free validation and reads back the registered ID, version and
source path. Stop for owner confirmation on a rights hit. Registration does not
install the plugin; the owner installs **tkt** from **Personal** by clicking **＋**.
Register the rebuilt directory for the new version and choose **Update** when offered.
Check the loaded skill bytes in a fresh chat. A 2026-11-08 disposable probe found that
same-version re-registration left installed and actively loaded skill bytes unchanged;
a `+local` version change exposed the client's Update action. Registration is not proof
of delivery to a new chat. See [the update evidence](../evidence/kimi-plugin-live-update.md);
post-Update fresh-session timing remains unverified.

Verified 2026-11-08: the rights scan was clear, native validation returned zero errors
and warnings, and registration read back `tkt` version `0.4.0` with all four skills.
After owner installation, model invocation loaded `tkt:tkt-core`; its manifest, skill
body and linked `references/commands.md` matched the package byte for byte. A
read-only `tkt query --all-context --status in_progress -o json` returned the current
project's tickets. Update timing and non-macOS installation remain unverified.

`tests/plugin_manifests.rs` keeps `.kimi-plugin/kimi.plugin.json` on the Cargo
version. Local release preparation updates it with the other manifests, and release
archives include a self-contained Kimi bundle. GitHub publication does not register,
install or refresh that personal plugin.

## Kiro Crew app delivery

The current vendored deployer also builds and installs a Kiro Crew app when
`~/.kiro/crew` exists. `node tools/deploy.mjs kirocrew build` stages the app;
`node tools/deploy.mjs kirocrew install` installs/enables its four workflow skills.
The app path is separate from the Kiro CLI skill scan. Read the deployer output:
a verified-local-owner or third-party-trust refusal leaves delivery pending and
prints the remaining owner commands; do not treat a warning as successful app
activation. Generated release authority and the other harness ownership guards
remain unchanged.

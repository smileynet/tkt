# Tkt

A git-native ticket tracker where tasks are markdown files and `git push` is the claim protocol.

- **~50ms reads** — tickets are local files, not API calls
- **Single binary** — no runtime dependencies beyond `git`
- **Race-safe** — concurrent sessions get unique IDs automatically
- **Dependency graph** — only shows you what's actually unblocked
- **AI-agent friendly** — structured output, deterministic frontier
- **Zero config** — initialize with `tkt init` in any git repo

## Quick Start

[Install tkt](#install) first. For GrungeBytes projects, use the [Depot Studio instructions](https://monolith.taileb70f7.ts.net:8792/studio/feature-decisions.html#install) and the Forgejo release below.

Agents and scripts can discover every command and flag with `tkt capabilities
-o json`, including input schemas, aliases, mutation modes and output formats.
See the [manifest reference](skills/tkt-core/references/capabilities.md).

```bash
tkt init

tkt new auth --title "Implement authentication" \
  --body $'# Implement authentication\n\n## Intent\n\nProtect the API with JWT access and refresh tokens.\n\n## Acceptance criteria\n\n- [ ] Users can authenticate and refresh their session.' \
  --validation "Authentication and session refresh pass integration tests"
# → ✓ created 01 auth

tkt new api --title "Build API" --blocked-by 01
# → ✓ created 02 api

tkt ready
# → Ready (1):
# →   01  Implement authentication

tkt close 01 --check-all \
  --evidence "Authentication and refresh integration tests pass" \
  --resolution "JWT access and refresh tokens shipped"
# → ✓ closed 01 auth

tkt ready
# → Ready (1):
# →   02  Build API
```

Dependencies resolve automatically. Close a task and its dependents appear in the frontier.

## Install

### GrungeBytes release

[Depot Studio setup](https://monolith.taileb70f7.ts.net:8792/studio/feature-decisions.html#install) · [Updates and rollback](https://monolith.taileb70f7.ts.net:8792/studio/feature-decisions.html#updates) · [Forgejo 0.7.0](https://monolith.taileb70f7.ts.net:8820/grungebytes/tkt/releases/tag/v0.7.0) · [All releases](https://monolith.taileb70f7.ts.net:8820/grungebytes/tkt/releases)

Connect to Tailscale and sign in to GrungeBytes Forgejo. Download the uploaded archive ending in `windows-x64.zip`, `linux-x64.tar.gz` or `macos-arm64.tar.gz` for your machine and the same release’s `SHA256SUMS.txt`. Skip automatic source archives. Follow [Depot’s checksum steps](https://monolith.taileb70f7.ts.net:8792/studio/feature-decisions.html#install). Stop if the filename is missing or the full SHA-256 differs. Extract to a fresh folder outside the project. Choose the platform binary for the CLI. Archives named after agents contain plugins only.

With Git on PATH, check for an existing installation with `Get-Command tkt -All` or `command -v tkt`. If found, follow [Updates and rollback](#updates-and-rollback). Otherwise run the commands from the folder containing the executable.

**Windows PowerShell**

```powershell
$bin = Join-Path $HOME ".local\bin"
New-Item -ItemType Directory -Force -Path $bin | Out-Null
Copy-Item .\tkt.exe $bin
$env:Path = "$bin;$env:Path"
```

**Linux or Apple Silicon Mac**

```sh
mkdir -p "$HOME/.local/bin"
install -m 755 ./tkt "$HOME/.local/bin/tkt"
export PATH="$HOME/.local/bin:$PATH"
```

Add that folder to your user Path or persist the export in your shell profile. Check `tkt --version` for 0.7.0. For project decisions, install [feat 0.10.0](https://monolith.taileb70f7.ts.net:8820/grungebytes/feat/releases/tag/v0.10.0) next using [Depot Studio setup](https://monolith.taileb70f7.ts.net:8792/studio/feature-decisions.html#install). In a trusted Git checkout, run `feat-cli doctor -o json` and `tkt feature-provider -o json`. Both paths must resolve to the same installed executable and both SHA-256 values must match. Stop on a mismatch.

### Updates and rollback

Keep the previous verified packages. Check the active path, close processes using tkt and repeat the checksum and copy steps for the same destination. For package-managed installs, use the original package manager. Update tkt before feat, then check versions and the provider again. To roll back, reinstall the previous compatible packages and repeat those checks. Update [Codex plugins](#codex-plugin) separately.

### Alternative distribution channels

The public packages below have their own release schedule. For the reviewed GrungeBytes build use Forgejo above.

#### Pre-built binaries on GitHub

```bash
# macOS / Linux
curl -fsSL https://github.com/smileynet/tkt/releases/latest/download/tkt-installer.sh | sh

# Windows (PowerShell)
irm https://github.com/smileynet/tkt/releases/latest/download/tkt-installer.ps1 | iex
```

### From crates.io

Compiling tkt requires Rust 1.85.0 or newer.

```bash
cargo install tkt
```

### With cargo-binstall (pre-built, no compile)

```bash
cargo binstall tkt
```

### From source

Requires Rust 1.85.0 or newer and an SSH key registered with Forgejo. This builds the current default branch.

```bash
git clone ssh://git@monolith.taileb70f7.ts.net:2222/grungebytes/tkt.git
cargo install --locked --path tkt
```

### Verify

```bash
tkt --version
# → tkt <version> (<commit>)
```

**Requirement:** `git` on PATH.

### Upgrading from v0.4.0

Install the new version by any method above. Existing tickets and valid settings are
kept. Check five things:

- **Upgrade everyone on a project together.** v0.4.0 cannot read a ticket retired with
  `tkt cancel`. It skips that ticket with a warning, and its `validate` fails.
- **Rerun `tkt validate --strict` before relying on it in scripts.** New checks can fail
  a project that passed before, for example on references to tickets that do not exist
  or closed tickets without a resolution.
- **Fix any setting tkt now rejects.** v0.4.0 accepted invalid values such as
  `priority.warn_unknown = "maybe"`. Commands now stop and name the setting, its file
  and the values allowed. Edit that file to correct it.
- **Turn commit hooks back on if you rely on them.** Ticket commits now skip them, so
  a secret scanner or other pre-commit check no longer runs. To run them, set
  `hooks = "run"` under `[commit]` in `.tickets/config.toml`.
- **Replace the old skill** as described next.

Run `tkt init --write` to refresh the tkt section of `AGENTS.md`. Text outside the tkt
markers is kept.

### Upgrading skills from v0.4.0

The v0.4.0 installer linked one skill named `tkt` into the Kiro, Claude and Codex
skill roots. The new plugins provide four `tkt-*` skills. Before installing a
plugin or deploying the new skills, remove the old links from a current source
checkout (Node 22+):

```sh
node tools/migrate-legacy-skills.mjs --source /absolute/path/to/old-tkt/skills/tkt
# Inspect the JSON plan, then apply the same source:
node tools/migrate-legacy-skills.mjs --source /absolute/path/to/old-tkt/skills/tkt --execute
```

Use the old link target, even if you upgraded that checkout and `skills/tkt` no
longer exists. The command defaults to a preview and removes only matching symlinks;
it preserves their targets. A regular directory, a link to another source, or a root
outside your home stops cleanup before any changes. Review those cases manually.
On Windows, Git Bash usually copied the skill instead of linking it, so the command
reports `not a legacy symlink` and removes nothing. Check that `.kiro/skills/tkt`,
`.claude/skills/tkt` and `.codex/skills/tkt` in your home folder hold no changes of
your own, then delete those three folders.
Then install the plugin below or run `node tools/deploy.mjs` once for bare skills.
Restart chats to discard previously loaded skills. This migration does not change
legacy steering files or install the Rust CLI.

### Codex plugin

Verify and extract `tkt-0.7.0-codex.tar.gz` from the same Forgejo release into its own versioned folder. Replace `TKT_FOLDER` with the absolute path containing `.agents/plugins/marketplace.json`. Keep that folder and install the CLI separately.

```sh
codex plugin marketplace add "TKT_FOLDER"
codex plugin add tkt@tkt
codex plugin list -m tkt --json
```

Check that tkt is enabled at version 0.7.0. Start a new session and look for `tkt-work`.

To replace a dedicated local marketplace, verify the new archive first and keep the previous folder. Check the source with the list command above. Only for a marketplace you created solely for this plugin, run `codex plugin remove tkt@tkt`, then `codex plugin marketplace remove tkt`. Repeat setup with the new folder or the previous one for rollback.

For local development, use the checkout’s absolute path instead.

After edits, run `node tools/deploy.mjs` once to refresh the cached plugin and harness roots,
then start a new chat. The skill installer skips Codex scan roots when this plugin
is enabled, removing only copies it previously installed. `--allow-dual` overrides
that guard.

### Kimi Work plugin

Build the self-contained package from a source checkout (Node 22+):

```sh
node tools/build-kimi-plugin.mjs
python3 /path/to/plugin-builder/scripts/validate_plugin.py dist/kimi-plugin
bash /path/to/plugin-builder/scripts/register_personal.sh dist/kimi-plugin
```

Run registration inside a Kimi session with the plugin-builder tools available. The
workflow scans package rights, validates the catalog metadata, registers the local
plugin and reads back its identity. Stop for owner confirmation if the rights scan
reports a hit. Registration does not install the plugin: open **Personal** on the
plugins page and click **＋** beside **tkt**.

The package supplies the four workflow skills and their linked references. Install
the `tkt` CLI and Git separately; the package has no hooks, MCP servers, commands or
setup script. For a new version, rebuild and register the same directory, then choose
**Update** in **Personal** when offered. Same-version registration left installed
skills unchanged in testing. Verify the skill in a fresh chat. Delivery timing remains
unverified. A GitHub release does not register, install or refresh Kimi plugins.

### Claude Code and Antigravity

For GrungeBytes, verify the corresponding `-claude.tar.gz` or `-agy.tar.gz` release archive and follow its bundled README. The example below uses the public GitHub marketplace.

```sh
claude plugin marketplace add smileynet/tkt
claude plugin install tkt@tkt
```

The Claude plugin supplies the four workflow skills and session context from the
launch project's tickets. Its hook requires Claude 2.1.310+ and Node 22+. Install
the CLI separately; plugins do not supply the Rust binary. Codex and Antigravity
receive no Claude hooks.

For a source checkout, `node tools/deploy.mjs` deploys the skills once per supported
harness and builds the Antigravity plugin when configured. Node 22+ is a maintainer
prerequisite, separate from the installed tkt binary's Git requirement.

The GitHub marketplace example follows its development default branch.
Stable plugins use the release-only `stable` ref after verified publication; version
fields do not pin a default-branch install. Prebuilt/registry commands install published
versions, not staged candidates. See [release maintenance](docs/releasing.md) for
channels and update boundaries, and restart chats after plugin refresh.

## Usage

### See what's ready to work on

```bash
tkt ready                   # human-friendly
tkt ready --json            # machine-readable (JSON Lines)
tkt ready --priority high   # urgent/high eligible frontier only
```

Shows open tasks with all dependencies satisfied, sorted by priority then ID. The ready priority option is a threshold: `urgent` selects urgent only, `high` adds high, `medium` adds medium and unset-priority tickets, and `low` includes the full frontier. It composes with parent, context, capability, ownership and eligibility filtering without changing order or JSON fields. By contrast, `tkt query --priority high` is an exact stored-priority filter over the corpus, not a readiness or threshold view.

### Create tasks

```bash
tkt new fix-login --title "Fix login timeout"
tkt new fix-login --title "Fix login timeout" --priority high
tkt new fix-css --title "Fix CSS overflow" --tags frontend
tkt new deploy --title "Deploy to staging" --blocked-by 01,02
tkt new spike --title "Research caching" --status backlog
tkt new train-model --title "Train ML model" --requires gpu,linux
```

New tasks default to `open` (frontier-eligible). Use `--status backlog` only for work you're deliberately deferring — like the research spike above — not for actionable work you just discovered.

Batch creation for related work:

```bash
tkt batch "api:Build API" "docs:Write docs" "tests:Add tests" --blocked-by 01
```

For scripted creation, `tkt new -o json` preserves the existing `result` and
optional `hints` fields and adds `id` plus repository-relative `path`. Batch JSON
is one object with a `tickets` array containing each `{id, path}` in input order.
These fields report the final allocation after any collision retry, so scripts do
not need to parse the human-readable result. Quiet JSON previews expose the same
identity fields.

### Claim and close

Body acceptance checkboxes use `--check-all` / `--ac`; frontmatter validation
criteria use one `--evidence` per index. Those counts are independent.

Create a complete ticket body with `tkt new example --body @brief.md`, `--body -`
for stdin, or literal text. New/batch accept `--template NAME` to read the whole
body verbatim from `.tickets/templates/NAME.md`; no interpolation is applied.
Default section prompts remain detectable as unfilled work by validation.

Claims record the invocation's agent identity as `assignee` when provided.
Ownership is separate from eligibility: another owner blocks claiming unless
`--force`, and ready hides other owners (or all owned tickets when unidentified).
An anonymous forced claim preserves the recorded owner. Query/ready expose ownership.
Assign open work to one agent before it starts with `tkt assign`. Find claims nobody
has touched with `tkt unclaim`; it releases them only with `--apply`.

```bash
tkt claim 03             # mark in-progress (visible to collaborators)
tkt assign 04 05 --to codex-worker   # reserve open work for one agent
tkt unclaim --older-than 24h         # list idle claims; add --apply to release them
tkt close 03 --note "Deployed to prod"
# --evidence is repeatable — supply one per validation criterion:
tkt close 03 --check-all --evidence "unit tests pass" --evidence "deployed to staging" --resolution "Shipped"
```

`claim` is optional for solo work — `close` works directly on open tasks. Use `claim` in shared repos so others see what's taken. When a ticket has N `validation_criteria`, pass one `--evidence` per criterion (positional in order, or `N=text` to target criterion N).

### Edit tasks

Retire abandoned work with `tkt cancel ID --reason obsolete --note "why"`.
Duplicate/superseded reasons require `--by ID`. Active dependents require explicit
`--repoint` or `--drop-edges`; terminal dependents' obsolete edges are dropped and
named without changing their body/evidence. Inspect `--dry-run` first. Cancelled
is distinct from done and does not satisfy prerequisites; `tkt reopen ID` returns
cancelled work to open with its history retained. Close refuses cancelled work.

Ticket commits skip commit hooks by default; `[commit] hooks = "run"` opts in.
Only affected ticket/plan paths are committed, preserving unrelated staged files.
Push hooks still run. Use global `--no-push` for local filing without pushing,
or `[push] enabled = false` persistently; `new`/`batch` still fetch read-only so
allocated ids skip remote tickets. Run `tkt rebase` before later pushing
when IDs collide. Push failures name the durable local commit and retry action.

Rebase reports possible stale body references with file/line and ID mapping while
leaving prose unchanged, including in dry-run. Review ambiguous references manually.
Validation warns about missing local `#NNN` / `ticket NNN` citations; qualify external
issues as `owner/repo#NNN` or link them. Quoted code, URLs and headings are excluded.

```bash
tkt edit 02 --title "New title"
tkt edit 02 --body @brief.md   # replace specification, preserve existing notes
tkt edit 02 --blocked-by 01,03
tkt edit 02 --priority high
tkt edit 02 --parent 01           # hierarchy, independent of prerequisites
tkt edit 02 --parent ''           # clear parent
tkt edit 02 --tags backend,auth   # replace tags (empty clears)
tkt edit 02 --add-tag urgent --remove-tag someday
tkt edit 02 --status backlog       # pull from frontier
```

`tkt open 02` opens the first web link in a ticket, such as its pull request, in your
browser. `tkt open 02 --list` prints every link and opens nothing.

New and batch also accept `--parent ID`. Query emits the stored parent and
`tkt query --parent ID` filters children. Invalid parent targets and introduced
parent cycles are rejected before writing.

Parent, assignee and label-namespace declarations are optional, additive extensions;
existing tickets without them remain valid. Follow the [combined native relations
walkthrough](docs/native-relations.md) to create an effort with children, claim work
under an invocation identity, inspect progress and validate a single-select label
namespace. Parents close explicitly with their own acceptance and evidence.

### Tags & context

```bash
tkt context frontend         # set active context (auto-tags new tickets)
tkt new bugfix --title "Fix CSS" --tags frontend,urgent
tkt context --clear          # clear active context
```

Tags are the primary way to scope work to a subsystem. Set `--tags` when you create a ticket (retro-tagging rarely happens); the active context auto-applies tags to new tickets and scopes `tkt ready` output. One tag per ticket is the norm in multi-stream projects.

### Project health

```bash
tkt validate             # check for cycles, broken refs, contract issues
tkt validate --fix       # auto-repair fixable problems
tkt lint                 # normalize frontmatter; backfill missing numeric IDs from filenames
tkt lint --check         # CI mode: exit 1 if lint needed
tkt doctor               # full health check, including project settings looser than yours
tkt blocked              # show tasks stuck on dependencies
tkt sync-plan            # report ticket-vs-plan drift (advisory, exit 0)
tkt sync-plan --check    # CI gate: exit 1 on drift (plan default: docs/plan.md)
```

Consumers can opt into [ticket-policy checks in their own CI](docs/agents/enforcement-model.md).
The recipe is optional; enforcement depends on host settings and permissions.
It installs no workflow or hook and does not replace project-specific tests.

### Query

Use `tkt query --match sharing --tag cli --fields id,status,title -o json` for focused lookups. `--match` is a case-insensitive literal substring over title/body (empty matches all); repeat `--tag` to require every exact, case-sensitive tag. These combine with status, priority, parent and active context; `--all-context` bypasses only context. `--fields` is a comma-separated list of top-level query keys, in requested order. Missing optional values become null; unknown, empty or duplicate names are errors. With projection, `-o json` emits JSON Lines and `-o text` (the default) emits headerless tab-separated JSON values, preserving escaped tabs/newlines. Without projection the existing JSON Lines output is unchanged.

Claim, close, and status edits update existing `docs/plan.md` rows in their own
commit. Commit or stash plan changes first. Missing rows remain warnings until
`tkt sync-plan --fix` appends them under Unplanned tickets. A plan that lists only the
next few tickets can set `plan.partial = true` in `.tickets/config.toml`: its missing
rows are then neither reported nor added. Without a plan, ticket
mutations create none. Use explicit sync-plan for alternate plan paths.

```bash
tkt query                        # context-scoped tickets as JSON Lines
tkt query --all-context          # bypass context without changing it
tkt query --status open          # filter by status
tkt query --priority high        # filter by priority
```

Query preserves tag context and reports actual narrowing on stderr. `--all-context`
bypasses context while keeping explicit status, priority and parent filters.
JSON includes tags, validation criteria, requirements, ownership and eligibility;
unknown or unparsed stored fields appear as raw strings under `frontmatter`. Query and ready
JSON keep historical `blocked_by` and add `pending_blockers` for missing or non-done
prerequisites. Combining `-q` with `-o json` keeps structured JSON output.

The deep-audit template rule inspects actual intent and acceptance sections. Quoted template
examples are ignored; real empty/default prompts and placeholder criteria still
warn, including checked placeholders. Missing historical evidence remains visible.

### Migrate from other tools

```bash
tkt migrate --detect          # detect current ticket format
tkt migrate --from tk --dry-run  # preview tk-format conversion without writing
tkt migrate --from tk --confirm  # apply the reviewed conversion
```
## Agent eligibility

Identify each invocation with global `--agent <lowercase-slug>` or `TKT_AGENT`; the flag wins and identity is never stored in config. `ready` and `claim` apply ticket agent eligibility. Missing identity sees unrestricted work only; `ready` reports hidden restricted work on stderr. Use `claim <id> --force` only as an explicit scheduling override.

Create or replace eligibility with mutually exclusive `--agents codex,claude` or `--exclude-agents antigravity` on `new`, `batch`, and `edit`; `edit --agents ''` or `edit --exclude-agents ''` clears it. Frontmatter stores one optional signed `agents` list: `["codex", "claude"]` allows either, `["!antigravity"]` excludes that agent, omission allows everyone. Lists must be nonempty, homogeneous in sign, duplicate-free, and contain lowercase alphanumeric/hyphen slugs. Serialization sorts names. `ready` human/JSON and `query` JSON expose the policy (`agents: []` in JSON means unrestricted). `query` honors tag context but never filters by current agent. Tags scope work streams; `requires` remains all-of machine capabilities; eligibility is separate from ownership after claim.


## Task Format

```yaml
---
id: "01"
title: "Implement authentication"
status: open
blocked_by: []
priority: high
tags: [backend, auth]
requires: [gpu]
validation_criteria:
  - "JWT tokens issue correctly (test: auth_test::jwt_issue)"
---

## What to build
JWT-based auth with refresh token rotation.

## Acceptance criteria
- [ ] JWT tokens issued on login
- [ ] Refresh token rotation works
```

Tasks are just files in `.tickets/`. Edit them by hand anytime — tkt reads whatever's there. One exception: don't hand-edit `status` to `done`. Use `tkt close` so the acceptance-criteria, resolution, and evidence gates run (`tkt validate` flags done tickets closed by hand). Generic creation and status-edit commands reject `done`.

## Ticket numbers across branches

By default, `new`, `batch` and GitHub import observe local tickets, the tracked publication upstream and the integration branch. Git fetches the integration tree without merging it. Publication keeps its original target. Use one creator at a time in this mode. Concurrent reads can still produce duplicates.

For parallel writers, check `tkt capabilities` for `allocation` and `draft` on **every** client before rollout.

1. Pause creation. Reconcile all branches, forks, offline work and previously assigned numbers. Choose the highest number ever issued as the floor.
2. Select a single writable remote. Configure `remote` and `branch` under `[allocation]` in `.tickets/config.toml` when multiple remotes exist or the advertised default differs from the integration branch. Keep the same authority across clones. Protect `tkt/allocations` against deletion and force pushes, restrict writers and exclude it from deployments. Never merge it.
3. Run `tkt allocation --init 123` once, replacing 123 with the reviewed floor. Inspect the remote ledger before enabling the following example on all branches.

```toml
[allocation]
remote = "origin"
branch = "main"
mode = "reserve"
```

A successful fast-forward on the shared branch assigns a number or contiguous range. Concurrent writers retry against the winning tip. Only eligible GitHub issues consume numbers. The ledger stores Git author metadata, request keys, input digests and counters. Treat it as repository data. Ordinary creators need push access to both destinations. The included GitHub merge check verifies the creation trailer, range position and slug digest when the origin ledger exists. Set the repository variable `TKT_REQUIRE_RESERVATIONS=true` to fail if the ledger disappears. Require this check and protect the integration branch against direct pushes. Preserve creation commits through review. The check assumes a trusted origin ledger and SHA-1 Git repositories.

### Interruption and offline work

- Keep the normal `new`, `batch` and `import` commands. Successful reserved JSON results include `allocation.request` and `allocation.state` set to `published`. The ticket commit carries a `Tkt-Reservation` trailer. Preview uses cached observations and assigns nothing.
- Inspect `tkt allocation`, `git status` and the latest commit after a failure. If no files or commit exist, retry the identical request in the same worktree. If a ticket is committed, verify its trailer and publish that commit. For a pending import journal rerun the original import. Review partial files before retrying. Once reconciled, `tkt allocation --abandon KEY` clears a leftover local marker. It never recycles numbers.
- Reserve mode refuses numbered creation with disabled pushes or `--no-push`. Save an unnumbered local draft with `tkt draft investigate --body "Reproduction steps"`. Use `tkt new investigate --body @PATH` with the returned path once connected. Drafts stay in worktree Git metadata and are never overwritten.

## Optional product gates

Commit .features/policy.json to opt a repository into the feat protocol. Start with version 2, provider "feat", close_gate "required" and a targets object such as {"windows":null}. A null candidate intentionally holds product closures. Use the Feat installer for feat-cli alongside tkt or set git config --local tkt.featPath to a trusted absolute executable outside the project. The repository cannot supply a shell command. Verify support under config.features in tkt capabilities -o json.

New tickets get suggested features. Claim and reopen show active requirements, exclusions and pending decisions. In opted-in projects reopen accepts completed work too. Before close writes the ticket or plan, tkt requires a passing result for this ID and HEAD, even during dry run, local-only operation and forced closure. A missing provider, incompatible response, stale proof or unmapped product scope blocks closure. The result is recorded in the resolution. A rejected gated push retains the local commit without automatic rebase. Revalidate on the updated base.

The integration uses literal arguments, a 15-second direct-child deadline and a 1 MiB output limit. Repositories without the policy need no provider. Like all local checks, it cannot prevent direct Git edits, untrusted client replacements or false attestations. Protect policy and register changes through normal review.

## Configuration

Optional. Create `.tickets/config.toml` to customize behavior:

```toml
[push]
enabled = true              # false to skip pushing; new/batch still fetch read-only to skip remote ids

[close]
require_checked_acs = true  # require acceptance criteria checked before close
require_resolution = false  # require --note when closing

[validate]
# Project-specific ratchet: grandfather historical closures below this numeric ID.
missing_resolution_before_id = "36"

[audit]
# Separate resolution-quality cutoff; acceptance/evidence checks still apply.
resolution_baseline_id = "36"

[ready]
default_env = ""            # filter frontier by environment

[new]
default_priority = "medium" # default priority for new tasks

[machine]
capabilities = "gpu,linux"   # capabilities this workstation provides (filters tkt ready)

[labels.triage]
single_select = true
values = ["needs-info", "ready-for-agent"]
```

Label namespace declarations are parsed as project configuration; malformed or
unknown namespace fields are configuration errors. Validation checks declared
tag values and rejects multiple tags in single-select namespaces. The existing narrow configuration syntax requires a single-line,
double-quoted JSON-style string array for `values` (no trailing comma); it is not
a full TOML parser. `tkt validate` also checks parent references for missing targets and cycles.
`tkt config` and `tkt config --help` show the actual user configuration path,
respecting `XDG_CONFIG_HOME` and the operating system's configuration directory.

Use `tkt config --project --set close.require_resolution=true` or
`--project --unset close.require_resolution` for shared settings. Writes validate
known values, serialize native booleans and replace atomically; they do not create
a Git commit. Detached-HEAD project writes warn. Without `--project`, writes keep
the user scope; `--get`/`--list` inspect user values and `--show` inspects project values.

`requires` is the canonical eligibility field. Existing `env: corp` or `env: personal`
tickets remain compatible: tkt treats that value as one required capability. Do not combine
a non-`either` `env` with `requires`; use `requires: [corp, gpu]` when both are needed.
`CREW_ENV` and `ready.default_env` remain legacy ways to supply one capability.

User-level defaults in `~/.config/tkt/config.toml`. Project config overrides.

```bash
tkt config --list          # list user configuration values
tkt config --show          # show resolved config with sources
tkt config --set push.enabled=false
```

## AI Agent Integration

`tkt --help` points to the complete command-schema inventory. `tkt init` prints
agent setup recommendations: persist project instructions with `tkt init --write`,
then install workflow skills separately through the [Codex plugin](#codex-plugin),
[Kimi Work plugin](#kimi-work-plugin), [Claude/Antigravity plugins](#claude-code-and-antigravity),
or `node tools/deploy.mjs` from a source checkout. Installing the CLI alone does not
install workflow skills.

Works with **Kiro**, **OpenCode**, **Claude Code**, **Codex**, **Kimi Work**, **Cursor**, **Copilot**, and **Windsurf**.

`tkt init --write` puts a short block (under 1,500 characters) in AGENTS.md. It
points to `tkt manual`, which prints the full rules when an agent needs them. To keep
a copy of the manual in the repository, run
`tkt init --agent-only --write docs/agents/tkt-reference.md`. Later `tkt init --write`
runs refresh that copy. Running it in a project with the older, longer block replaces
the block and keeps everything outside its markers.

To write the block yourself, start with:

```markdown
tkt ready              # see what's unblocked
tkt claim <id>         # mark in-progress
tkt close <id> --check-all --evidence "proof per criterion" --resolution "what was done"
```

Deploy agent instructions for all supported tools at once:

```bash
tkt init --all         # writes AGENTS.md, CLAUDE.md, .cursor/rules/, .kiro/steering/, etc.
```

Solo agent: `tkt ready` → select from the plan or user request → verify work → `tkt close <id> --check-all --evidence "proof per criterion" --resolution "..."`.

Multi-agent: recheck the selected ID with `tkt ready` under the same identity and context immediately before `tkt claim <id>`. Verify published ownership before work. On push failure, compare local and remote commits and assignee before retrying publication. Resume your existing claim across model changes.

Structured output everywhere: `tkt ready --json`, `tkt query`, `tkt validate --brief`.

## Environment Variables

| Variable | Effect |
|----------|--------|
| `CREW_ENV` | Filter frontier by environment (legacy; prefer `machine.capabilities` config for new projects) |
| `TKT_ASCII=1` | ASCII-only symbols (✓→\[ok\], ✗→\[err\]) |
| `NO_COLOR=1` | Disable ANSI color |
| `TKT_ADVICE=0` | Disable advisory hints (similar tickets, the batch nudge, reopened tickets that keep an owner, branch and anonymous-author notices) |
| `TKT_DEBUG=1\|true\|log\|file` | Debug output to the local debug log |
| `TKT_DEBUG=stderr\|human` | Human-readable debug output to stderr |
| `TKT_DEBUG=json` | Debug output as JSON Lines on stderr |
| `DO_NOT_TRACK=1` | Disable telemetry and update-check requests/cache refresh |

User configuration `debug = true` also defaults to the log file. Set
`debug.format = "human"` or `"json"` explicitly for stderr output.

Global `--dry-run` preserves telemetry consent, event data and diagnostics.
Consent/clear previews avoid resolving platform user folders. Ordinary telemetry
status can prune old local events; preview skips that cleanup.

Previews also leave Git refs, locks and cadence/update caches untouched. Remote-backed
previews use cached refs and report that final allocation/publication remains
unresolved; a preview does not certify a future push or consumer result.

Known policy values are parsed strictly: booleans accept true/false/1/0/yes/no,
evidence accepts true/warn/false, and priority/environment defaults use their
declared values. Invalid effective settings report the key, value and source;
project values override user defaults. Unknown keys retain warning compatibility.

Skipped unparseable tickets remain nonfatal diagnostics. With `-o json`, each
warning is a JSON object on its own stderr line (`warning.kind`, `path`, `message`),
separate from result stdout. Human warnings honor ASCII mode. Empty results with
skip warnings differ from an empty corpus; exit 0 does not establish corpus health.

## Local dashboard

Share the delivery dashboard on an explicit LAN interface with
`node tools/serve-dashboard.mjs --host YOUR_LAN_ADDRESS --port 8765`.
See [LAN hosting](docs/dashboard-lan.md) for the address, served-file scope and
process lifecycle. The default interface is loopback when `--host` is omitted.

## Contributing

Found a bug? [File a report](https://github.com/smileynet/tkt/issues/new?template=bug_report.md).
Want a feature? [Request it](https://github.com/smileynet/tkt/issues/new?template=feature_request.md).

Before each code commit, run `mise run check`. The former automatic push/PR CI
workflow has been removed; remaining hosted workflows are manual-only. Local
pre-push checks are [explicitly opt-in](docs/optional-pre-push.md), not installed by default.

## Release maintenance

[Release staging](docs/release-staging.md) covers the pinned generator and manual
artifact builds. [Release maintenance](docs/releasing.md) covers preparation,
verification, the sole reviewed CI publisher and recovery. Maintainers need Node
22+, locked npm dependencies, mise, Rust and cargo-dist 0.32.0. Publication requires
separate authorization after candidate, install and final audit gates.

## License

[MIT](LICENSE)

## Detailed behavior

The [command reference](skills/tkt-core/references/commands.md) owns exhaustive flags and behavior for parent progress/scoping, criterion transfer, plans, readiness, configuration, undo, notes, import, reports, hooks and previews. Recovery guides cover [undo](docs/undo.md), [ticket notes](docs/ticket-notes.md), [GitHub import](docs/github-import.md), [reports](docs/done-report.md), [lifecycle hooks](docs/lifecycle-hooks.md), [optional Git hooks](docs/optional-hooks.md), [plan generation](docs/plan-projection.md) and [migration](docs/migration-publication.md). See [role examples](skills/tkt-core/references/roles.md), [native write nudges](skills/tkt-core/references/native-hooks.md), and the [contributor contract](docs/agents/tkt-contract.md) before those specialized workflows.

Use the trusted installed tkt by absolute path with `feature-provider -o json` to resolve Feat in opted-in projects. Use the returned absolute path for automation. The installer registers feat-cli outside the project. Migrate any local tkt.ftrPath to tkt.featPath explicitly. Missing identity or changed bytes require a verified reinstall. Do not try another command from PATH.

## Structured ticket plans

Check `tkt batch --help` for `--input`. Preview with `tkt -o json --dry-run batch --input plan.json` (or `-` for stdin). Use one JSON object per invocation. Keep ordinary batch flags separate.

- Create with `{"create":[{"ref":"base","slug":"base","title":"Set up","body":"Intent and verification","criteria":[{"id":"smoke","text":"Smoke test passes"}],"tags":["core"],"depends_on":[],"features":["setup@1"]}]}`. Use `@base` for a local dependency in another row, or a full existing ID. Omit the checklist from body. Drop --dry-run to allocate. Only the applied result.ids are authoritative. Retry the same request in the same checkout to recover IDs. Inspect partial writes or publication failures before retrying. Review result.pending_links separately with feat maintain. Creation never changes decisions.
- Edit with `{"head":"FULL_HEAD_SHA","edit":[{"id":"01","title":"New title","depends_on":[],"tags":["core"],"criteria":[{"id":"smoke","text":"Smoke test passes"}]}]}`. Use git rev-parse HEAD. Supply only fields being replaced. Inspect result.changes and replace --dry-run with `--review DIGEST` from result.review. Keep targets clean.
- To migrate a legacy ticket explicitly, supply criteria matching its existing validation and checklist. Reconcile divergent text and transfers first. Stable IDs follow reordering. Changed text clears the check. Managed checklists contain only generated items. Put notes under a separate heading.

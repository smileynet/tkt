---
name: tkt-core
description: "Track git-native Markdown tickets in .tickets/ and compute the dependency-graph frontier. Use for tkt commands: ready, new, claim, close, edit, backlog/defer, blocked-by task graphs, and validate."
compatibility: Requires git
---

# tkt

Track tasks as markdown files in your git repo. One file per ticket in `.tickets/`, with status and dependencies in YAML frontmatter. tkt computes what's ready to work on next.

Ticket files own status/evidence. The plan owns intended sequence; `tkt ready` computes candidates. Orientation proposes or the user selects a ticket; execution claims that selection, not automatically the first row.

Agent setup: `tkt init` recommends instructions (`--write`), separately installed workflow skills and `tkt capabilities -o json`. CLI installation excludes skills.

## Concurrent ticket creation

Use returned IDs. Before new, batch or import, check the installed CLI with `tkt capabilities -o json` and command help. Without tkt, keep an unnumbered proposal. Never hand-allocate an ID. In legacy, mixed or observe mode, use one designated creator across all clones. Stop if the writer is unclear. Parallel creation requires every writer to use the same initialized reserve ledger. Use `tkt draft` offline only when supported.

Preview-only requests stop at `--dry-run`. Preview IDs are provisional. For requested creation, preserve tag context, templates, validation criteria and dependencies. Create within scope, then show final IDs, blockers and publication state for review and ask what to change.

After interruption, inspect the working tree, index, commit trailers and fetched target branch. Match the exact ticket contents and identity, including every batch member or immutable import source. Already published? Report it once. For a retained matching local commit, retry only its push after checking divergence and scope. Resolve conflicts or uncertain state before proceeding. For supported reservations inspect `tkt allocation` and reuse the receipt with identical inputs only if no ticket was written. Resume pending imports with the original arguments per [import recovery](references/commands.md). Never steal a marker or repeat creation to fix a failed push.

## Jobs to be done

| When I'm... | I want to... | Command |
|---|---|---|
| Discovering CLI commands and flags | read the complete structured inventory | `tkt capabilities -o json` ([schema reference](references/capabilities.md)) |
| Routing tickets to agents | allow either named agent or exclude named agents | `tkt new <slug> --agents codex,claude` / `--exclude-agents antigravity` |
| Starting a work session | see what's unblocked and prioritized | `tkt ready` |
| Planning today's work | see only urgent/high eligible work | `tkt ready --priority high` (threshold; unset priority counts as medium, while `tkt query --priority high` is an exact stored-priority match) |
| Planning future work | create tickets without them cluttering the frontier | `tkt new <slug> --title "..." --status backlog` |
| Ready to start something | promote a backlogged ticket to actionable | `tkt edit <id> --status open` |
| Grabbing a task in a shared repo | signal that I'm working on it | `tkt claim <id>` |
| Finishing a task | prove it's done with evidence | `tkt close <id> --check-all --evidence "..."` |
| Recording a decision or observation | append an attributable note without an editor | `tkt note <id> --append "..."` |
| Recovering an immediately mistaken mutation | preview and revert a recognized HEAD safely | `tkt --dry-run undo` then `tkt undo` |
| Discovering work during implementation | capture it as a separate ticket without losing focus | `tkt new <slug> --title "..."` (open — or `--status backlog` only if genuinely deferred) |
| Creating several related tickets at once | one commit/push instead of N; share `--tags`/`--blocked-by` | `tkt batch "slug:title" "slug:title" ... --tags STREAM` |
| Coordinating primary/workers or handing off ownership | keep identity separate from machine capabilities | Read [role examples](references/roles.md) |
| Preparing a completed-work report | inspect Git dates and explicit unknowns | `tkt done --week -o json` |
| Reading a PR or doc a ticket links to | get its links without opening a browser | `tkt open <id> --list` |
| Checking project health | find cycles, broken deps, stale WIP | `tkt validate` / `tkt audit` |
| Querying tickets | filter text/tags and select fields | `tkt query --match sharing --tag cli --fields id,status,title -o json` |
| Working in a specific environment | see only relevant work | Set `machine.capabilities` in config (or `CREW_ENV=corp` for legacy env filtering) → `tkt ready` filters by `requires` |
| Keeping a plan in sync | report drift between tickets and plan doc (advisory) | `tkt sync-plan` (add `--check` to gate CI) |
| Scoping work to a subsystem | filter frontier by tags | `tkt context backend` → `tkt ready` shows only matching |
| Returning to unscoped view | clear tag filter | `tkt context --clear` |
| Importing from another tool | preview, review, then convert foreign tickets | `tkt migrate --from tk --dry-run` → `tkt migrate --from tk --confirm` |
| Trying the GitHub issue bridge | preview a bounded create-only import | `tkt import --github --repo OWNER/NAME --dry-run` |

For full flags and options, see [commands.md](references/commands.md).

**Creation/edit:** Supply a complete body with `new --body text|@file|-` or new/batch `--template NAME`; `edit --body` preserves notes. Fill intent/acceptance prompts before validation. Backlog is only for deferred work. `edit --blocked-by` replaces the full list, so retain existing blockers explicitly.

---

## Agent eligibility

Claim, close, and status-changing edit synchronize existing `docs/plan.md` rows in
the same commit. Commit or stash plan edits first. Missing rows remain warnings
until `sync-plan --fix` appends them under Unplanned tickets, unless the project sets
`plan.partial = true` for a plan that lists only the next few. Without a plan file,
mutations create none. Alternate plans require explicit `sync-plan [PLAN]`.

Identify each invocation with global `--agent <lowercase-slug>` or `TKT_AGENT`; the flag wins and identity is never stored in config. `ready` and `claim` apply ticket agent eligibility. Missing identity sees unrestricted work only; `ready` reports hidden restricted work on stderr. Use `claim <id> --force` only as an explicit scheduling override.

Create or replace eligibility with mutually exclusive `--agents codex,claude` or `--exclude-agents antigravity` on `new`, `batch`, and `edit`; `edit --agents ''` or `edit --exclude-agents ''` clears it. Frontmatter stores one optional signed `agents` list: `["codex", "claude"]` allows either, `["!antigravity"]` excludes that agent, omission allows everyone. Lists must be nonempty, homogeneous in sign, duplicate-free, and contain lowercase alphanumeric/hyphen slugs. Serialization sorts names. `ready` human/JSON and `query` JSON expose the policy (`agents: []` in JSON means unrestricted). `query` honors tag context but never filters by current agent. Tags scope work streams; `requires` remains all-of machine capabilities; eligibility is separate from ownership after claim.

## Status lifecycle

Claim records the invocation identity as optional `assignee`; ready hides other
owners and hides owned work when unidentified. `--force` overrides ownership
checks; anonymous forced claims preserve the recorded owner. This is independent
of allow/exclude eligibility. `assign <id> --to AGENT` reserves open work without
starting it; `unclaim --older-than 24h` lists idle claims, releasing with `--apply`.

```
backlog → open → in_progress → done
```

| Status | Meaning | Appears in `tkt ready`? |
|--------|---------|------------------------|
| `backlog` | Parked — not prioritized, not actionable yet | **No** |
| `open` | Available work or a parent container | **Yes** (if deps done and not a container) |
| `in_progress` | Claimed, actively being worked | **No** |
| `done` | Completed, verified | **No** |

**Key rule:** `tkt ready` only shows `open` tickets whose `blocked_by` are all `done`, excluding any ticket with direct children. Backlogged tickets are invisible to the frontier.

Only `tkt close` reaches `done`; new, batch and edit reject that status so closure gates run.

Retire abandoned work with `tkt cancel ID --reason REASON --note "why"`, not close.
Duplicate/superseded require `--by ID`; active dependents need explicit repoint/drop.
`tkt reopen ID` reopens cancelled work, preserving its history. Cancelled is distinct
from done and cannot satisfy prerequisites. See the command reference for edge handling.

Body AC checkboxes use `--check-all` / `--ac`; frontmatter `validation_criteria`
maps 1:1 by index to `--evidence`. Their counts are independent.

Hierarchy uses optional `--parent ID` on new/batch/edit, separate from prerequisites;
edit `--parent ''` clears it, and query `--parent ID` selects children. Invalid
parent targets and introduced cycles are rejected.

---

## Backlog workflow

Backlog is for work you've identified but are deliberately **deferring out of the current cycle**. Default new work to `open` — backlog is the exception, not the reflex.

**When NOT to backlog:** if the work could realistically be picked up once its blockers clear, it's `open` (frontier-eligible), not backlog. Discovered work found mid-task is usually actionable — create it as `open`, or `--blocked-by` if it depends on other tickets. Parking actionable work in backlog hides it from `tkt ready` and it gets forgotten. A growing backlog is a smell, not a safety net.

Legitimate uses of backlog:

- **Park future ideas** you have no plan to start yet (someday-maybe)
- **Defer low-priority items** that aren't worth doing this cycle
- **Hold work pending a decision** that hasn't been made

The test: *could this realistically be worked next once its blockers are done?* If yes → `open`. Only if it's genuinely speculative or deferred → `backlog`.

### Creating backlogged tickets

```bash
tkt new caching --title "Add response caching" --status backlog
tkt batch "cache:Response caching" "metrics:Add metrics" --status backlog
```

Default (no `--status` flag) creates as `open`.

### Promoting / demoting

```bash
tkt edit 15 --status open           # promote → now appears in tkt ready
tkt edit 07 --status backlog        # demote → disappears from frontier
```

### When to use backlog vs blocked_by

| Situation | Use |
|-----------|-----|
| "We'll do this someday, not now" | `--status backlog` |
| "We'll do this after ticket 03 is done" | `--blocked-by 03` (status stays `open`) |
| "We identified this but it's not scoped yet" | `--status backlog` |
| "This is ready but depends on another ticket" | `--blocked-by N` |

---

## Working tickets

### Solo workflow

```bash
tkt ready → orient/propose or user selects <id> → work → tkt close <id> --check-all --evidence "proof per criterion" --resolution "what was done"
```

### Shared repo (multiple agents)

```bash
tkt ready → orient/propose or user selects <id> → recheck ready → tkt claim <id> → work → tkt close <id> --check-all --evidence "proof per criterion" --resolution "what was done"
```

Immediately before claim, refresh `tkt ready` with the same invocation identity, tag context and parent scope. Require the selected open leaf, satisfied dependencies and machine requirements, eligibility and compatible ownership. An empty capability list disables machine filtering. Verify each required capability on the executing host even when listed. A direct claim preview can accept blocked work. If missing or stale, stop and report the reason. Never substitute another ticket.

After a rejection or missing acknowledgement, inspect local changes and fetch the target branch. Verify the exact claim commit, status and assignee there before shared work. If retained locally and still eligible, publish only that commit after checking divergence. A different winner or uncertain publication stops work. Never force or claim again automatically. For handbacks and resume, verify the original owner and reuse the existing published claim. See [roles](references/roles.md).

---

## Closing tickets (quality gate)

Closure is a verification event, not a status flip. The close command enforces quality. Never edit a ticket file to set `status: done` — that bypasses the AC/resolution/evidence gates and the push protocol. Always use `tkt close`; `tkt validate` flags done tickets with no Resolution section.

```bash
# Standard close with evidence
tkt close 03 --check-all --resolution "JWT auth with refresh tokens" \
  --evidence "56 tests pass" --evidence "POST /login returns 200 with token"

# Retire superseded work after reviewing dependents
tkt cancel 03 --reason superseded --by 12 --note "Replaced by the new design"
```

Match one evidence item to each validation criterion in order, independently of body checkboxes. Record the tested revision, command and result even under warning policy. Pending jobs and stale checks are progress only. For a failed push verify local and remote evidence before publishing the retained commit. Never repeat a published close.

Project config controls what's required at close time (resolution, checked ACs, validation evidence). See enforcement config in [commands.md](references/commands.md).

---

## Validation criteria and evidence

Machine-enforceable "definition of done":

```bash
# Create with criteria
tkt new deploy --title "Deploy to staging" \
  --vc "staging URL returns 200" --vc "smoke tests pass"

# Close with positional evidence (matches criteria order)
tkt close 05 --check-all \
  --evidence "curl staging.example.com → 200 OK" \
  --evidence "make smoke → 4/4 passed" \
  --resolution "Deployed via CI pipeline"
```

---

## Health checks

| Command | Job |
|---------|-----|
| `tkt validate` | Contract integrity — cycles, broken deps, invalid fields |
| `tkt audit` | Closure quality — unchecked ACs, TBD resolutions, stale WIP |
| `tkt audit --deep` | Evidence quality and actual unfilled template sections; quoted examples are ignored |
| `tkt sync-plan` | Plan drift — ticket status vs plan document (advisory; `--check` gates CI) |
| `tkt doctor` | Setup verification — current project or multi-project scan |
| `tkt lint --check` | Preview style and missing numeric-ID repairs without writing; bare `tkt lint` applies them |

Validation checks parent targets/cycles separately from prerequisites. Project
label namespaces declare `single_select` and a single-line double-quoted `values`
array; malformed declarations fail configuration loading. Validation enforces
declared values and single-select cardinality; undeclared tags remain free-form.
See the command reference for the narrow configuration syntax.

Invalid known policy values fail with key/value/source context instead of silently
weakening gates. Corpus skip warnings are nonfatal; `-o json` puts one structured
warning per stderr line, so distinguish an empty corpus from skipped invalid files.

Use `--strict` to treat warnings as errors, `--brief` for short output, `--fix` to auto-repair (validate and sync-plan). Full options in [commands.md](references/commands.md).

---

## Key behaviors

Rebase reports potentially stale body citations instead of rewriting prose.
Validation treats unqualified `#NNN`/`ticket NNN` as local references and warns
when missing; qualify external issues or link them, and use code formatting for examples.

- **Push on ticket mutation:** Ticket lifecycle/content mutations commit and push by default. Disable with `push.enabled = false` in `.tickets/config.toml`; configuration, context and other local writes have their own behavior.
- **Race detection:** Push rejected → tkt retries with new ID (new/batch) or reports the conflict.
- **Priority sort:** `tkt ready` sorts by priority bucket (urgent > high > medium > low) then by ID.
- **Surgical edits:** `tkt edit` only touches the field you specify — everything else preserved.
- **Env filtering (legacy):** Tickets with `env: corp` only appear in `tkt ready` when `CREW_ENV=corp`. No env field = visible everywhere.
- **Requires filtering:** Tickets with `requires: [gpu, linux]` only appear if `machine.capabilities` config includes all listed values. If a ticket has `env` but no `requires`, requires is synthesized from env for backward compat. Prefer `requires` over `env` for new tickets.
- **Tag context:** `tkt context backend api` sets a session-scoped filter. `ready`, `query`, and `blocked` only show tickets whose `tags` include all context-include tags and none of the context-exclude tags. `new` and `batch` auto-inherit context tags.
- **Scripted use:** Hints go to **stderr** in human mode. `-q` minimizes text; `-o json` stays structured with `-q`. Read creation `id`/`path` (batch `tickets[]`), not `result`. Set `TKT_ADVICE=0`/`off`/`false` to disable hints.

Query retains the active tag context by default and reports actual narrowing on
stderr. Use `tkt query --all-context` to bypass context for a whole-board audit
without changing stored context or the current environment.
Query includes tags, validation criteria, requires, ownership and eligibility;
unknown or unparsed stored fields are raw strings under `frontmatter`. Query and ready JSON
retain historical `blocked_by` alongside unfinished/missing `pending_blockers`.

---

## Creating tickets (content quality)

Before writing ticket body content, read [ticket-standards.md](references/ticket-standards.md). Every ticket needs:

1. Intent source (why does this exist?)
2. Context for a fresh agent (files to read, decisions made)
3. Behavioral outcome (what changes for the user)
4. Testable validation (acceptance criteria an agent can verify)

Set `--tags <stream>` at creation in multi-stream projects (one tag is the norm; omit in single-stream projects) — retro-tagging rarely happens, and tags are what scope `tkt ready`/`tkt context` to a subsystem.

Retag existing work with edit: `--tags a --tags b` replaces, `--tags ''` clears,
`--add-tag x` adds unique values, and `--remove-tag y` removes last. Edit does not
inherit active context tags or change that context.

---

## References

- [commands.md](references/commands.md) — exhaustive commands, flags, enforcement and recovery contracts, including parents, criterion transfer, plan projections, readiness, undo, notes, import, reports, hooks and previews
- [ticket-format.md](references/ticket-format.md) — managed fields and file format
- [ticket-standards.md](references/ticket-standards.md) — ticket content quality
- [wide-refactors.md](references/wide-refactors.md) — expand-contract sequencing
- [migration-assist.md](references/migration-assist.md) — foreign ticket schemas
- [roles.md](references/roles.md) — primary/worker and handoff examples
- [native-hooks.md](references/native-hooks.md) — optional write-nudge trust and recovery

Optional consumer CI can run strict validation and check-only lint after a pinned installation. Host settings determine whether results are required; see [enforcement configuration](references/commands.md#enforcement-config-ticketsconfigtoml). Remote previews use cached refs; final allocation/publication remains unresolved.

## Optional product gates

Projects with a committed .features/policy.json require feature proof before tkt close, including --force. Follow claim guidance and keep unresolved work open. Suggestions on new tickets are advisory. In these projects reopen also accepts completed tickets, preserves resolution history and reports current feature context. Missing providers block closure. Check the features entry in tkt capabilities before working in a gated repo.

Use the trusted installed tkt by absolute path with `feature-provider -o json` to resolve Feat in opted-in projects. Use the returned absolute path for automation. The installer registers feat-cli outside the project. Migrate any local tkt.ftrPath to tkt.featPath explicitly. Missing identity or changed bytes require a verified reinstall. Do not try another command from PATH.

## Structured ticket plans

Check `tkt batch --help` for `--input`. Preview with `tkt -o json --dry-run batch --input plan.json` (or `-` for stdin). Use one JSON object per invocation. Keep ordinary batch flags separate.

- Create with `{"create":[{"ref":"base","slug":"base","title":"Set up","body":"Intent and verification","criteria":[{"id":"smoke","text":"Smoke test passes"}],"tags":["core"],"depends_on":[],"features":["setup@1"]}]}`. Use `@base` for a local dependency in another row, or a full existing ID. Omit the checklist from body. Drop --dry-run to allocate. Only the applied result.ids are authoritative. Retry the same request in the same checkout to recover IDs. Inspect partial writes or publication failures before retrying. Review result.pending_links separately with feat maintain. Creation never changes decisions.
- Edit with `{"head":"FULL_HEAD_SHA","edit":[{"id":"01","title":"New title","depends_on":[],"tags":["core"],"criteria":[{"id":"smoke","text":"Smoke test passes"}]}]}`. Use git rev-parse HEAD. Supply only fields being replaced. Inspect result.changes and replace --dry-run with `--review DIGEST` from result.review. Keep targets clean.
- To migrate a legacy ticket explicitly, supply criteria matching its existing validation and checklist. Reconcile divergent text and transfers first. Stable IDs follow reordering. Changed text clears the check. Managed checklists contain only generated items. Put notes under a separate heading.

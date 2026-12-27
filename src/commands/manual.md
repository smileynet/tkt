# tkt manual

Ticket files own lifecycle status and closure evidence; docs/plan.md owns intended human sequencing. `tkt ready` computes eligible candidates; orient/propose or an explicit user request selects the ticket before claim and execution.
Use one designated creator unless all writers share an initialized reserve ledger. Check installed capabilities and report returned IDs after creation.
Recheck the selected leaf with ready under the same identity and context. Verify machine requirements and published ownership. Resume the same claim across model changes. After interrupted publication inspect the fetched branch and local commit before retrying a push.
Verify unconfirmed findings from any source. Tie one evidence item per validation criterion to the tested revision, independently of checkbox count. Pending checks are progress. Never re-close historical warnings.

Status mutations sync existing clean docs/plan.md rows in their commit; sync-plan --fix adds missing rows. If the plan lists only the next few tickets, set plan.partial=true: checks then judge only the rows it has, and --fix adds none. No plan file is created automatically. sync-plan compares all five lifecycle labels, accepts done or ✅ done and cancellation reasons, reports unknown cells, and leaves narrative parsing unchanged; --check/--strict gates drift, while plain reports remain advisory.

Command discovery: `tkt capabilities -o json` lists every command, flag and supported input value.

This project uses [tkt](https://github.com/smileynet/tkt) for work tracking. Tickets live in `.tickets/`.

```
tkt ready                                         # what to work on next
tkt claim <id>                                    # mark as in_progress (shared repos)
tkt close <id> --check-all --evidence "..." --resolution "..."  # mark done (--evidence: 1 per validation criterion, repeatable)
tkt new <slug> --title "..." [--tags stream]      # create work (defaults to open, on the frontier)
tkt edit <id> --status backlog                    # park a ticket off the frontier (deferred work)
tkt validate --brief                              # check for issues
```

### Status lifecycle

`open` (frontier-eligible, the default) → `in_progress` → `done`; `backlog` = parked, invisible to `ready`.

New work defaults to `open`. Use `--status backlog` only for work deliberately deferred out of this cycle — not for discovered work that's actually actionable.

Reach `done` only via `tkt close`; new, batch and edit reject done. Never hand-edit done (it skips the close gates).
Projects with a committed .features/policy.json require feature proof before tkt close, including --force. Follow claim guidance and keep unresolved work open.
Before close: promote durable outputs, trash only your disposable scratch/builds (including outside the repo), and record kept items with a reason and lifecycle scope in the Resolution. Record check commands/results and unavailable checks; distinguish observed behavior, human reports and user outcomes.
Hierarchy: new/batch/edit --parent ID; edit --parent "" clears. Query --parent ID selects children; hierarchy is separate from blocked_by prerequisites.
Optional native fields parent and assignee are additive: old tickets remain valid. Claim records assignee from invocation identity; eligibility is separate. Project [labels.<namespace>] accepts single_select = true/false and values = ["ready", "needs-info"] (single-line double-quoted array, no trailing comma); validate checks closed values and at-most-one tags, leaving undeclared namespaces free-form.
Parent containers are excluded from ready. Use tkt ready --parent ID for ready direct children; this native-parent-only filter intersects existing context, capability and invocation eligibility/ownership rules with unchanged priority/ID ordering. `tkt children ID` shows all direct children regardless of tag context, done/total (including cancelled in total) and cancelled separately; -o json emits one object. Progress leaves stored status unchanged; close parents explicitly with normal AC/evidence gates.
Ready --priority LEVEL is a threshold after those filters: urgent only, high adds high, medium adds medium and unset priority, and low includes the full frontier. For example, tkt ready --priority high keeps urgent/high work without changing ordering or JSON fields. Query --priority remains an exact stored-priority corpus filter.
Retag with edit: --tags replaces (empty clears), then --add-tag adds unique values, then --remove-tag removes last; repeat flags as needed. Edit preserves context.
Update checks default to 24h; user config update_check.interval accepts positive hours/days or never. TKT_UPDATE_CHECK=0 and DO_NOT_TRACK=1 still disable checks.
Missing source references on active tickets are advisory, including under --strict; validate.require_source_reference=true explicitly requires them.
Project structural frontier slot checks are info-only: source, acceptance and validation criteria; they do not change the ready queue.
Use tkt sync-plan --generate [FILE] for a full derived table: stdout by default, explicit owned region for file writes, global dry-run safe, human narrative outside preserved.
Optional tkt hooks install/check/remove/run manages advisory Git hooks explicitly; no hook is installed by init and existing mutation bypass stays unchanged.
Invalid known config policies fail with key/value/source context. Skipped invalid tickets produce stderr warnings (JSONL under -o json); exit 0 alone does not prove corpus health.
Query --match TEXT matches title/body case-insensitively; repeat --tag TAG to require all exact tags. --fields id,status,title projects keys: -o json gives JSON Lines, -o text gives tab-separated JSON values; absent optionals are null. Without --fields output is unchanged. Query preserves tag context; --all-context bypasses it without changing context. Query emits typed known fields and unknown raw frontmatter strings; pending_blockers omits done prerequisites but blocked_by retains history. -o json stays structured when combined with -q. New JSON adds final id/path; batch JSON adds tickets[{id,path}], including after allocation retry.
Deep audit ignores quoted template examples but flags real unfinished sections; checked placeholders remain unfilled content after closure.
DO_NOT_TRACK=1 disables update requests/cache writes. Rebase reports possible stale body citations without rewriting prose; qualify external issues as owner/repo#NNN or links, and quote examples as code.
Creation: new --body TEXT, @file or - (stdin); new/batch --template NAME reads .tickets/templates/NAME.md verbatim. Replace default prompts and cite the source. Edit --body likewise replaces the body while preserving existing notes.
Body AC checkboxes use --check-all/--ac; frontmatter validation_criteria maps 1:1 by index to --evidence. The counts are independent. A criterion closed without evidence is marked ✗ in the Resolution. close --force needs --resolution saying why; audit lists unproven-criteria and forced-closure.
Transfer unchecked body work with tkt move-ac SOURCE --ac N --to DEST (1-based full body AC ordinal). [>] and linked receiving back-references mean moved, not done. Retry the same transfer after interruption; validation/evidence fields stay unchanged and still require truthful close proof.
Retire abandoned work with cancel ID --reason duplicate|superseded|obsolete|wontfix --note "why"; duplicate/superseded need --by ID. Commands accept an ID without its leading zeros when only one ticket fits. Active dependents need --repoint/--drop-edges; terminal stale edges are dropped and named. Reopen cancelled work with reopen ID; cancelled is not done.
Ticket commits skip commit hooks by default (commit.hooks=run opts in); push hooks still run. --no-push defers the push but keeps local commits; new/batch still fetch read-only so ids skip remote tickets; run tkt rebase to resolve ID collisions before a later push.
Claim records --agent ownership; ready hides other owners, and claim --force overrides ownership. unclaim --older-than 24h lists claims whose last claim or note is older, with owner and last note; check that nobody is working, then add --apply to return them to open. It never runs by itself. Config --set/--unset default to user scope; --project writes shared settings without committing.

### Workflow

Single-agent: `tkt ready` → `tkt close <id> --check-all --evidence "proof per criterion" --resolution "..."`
Shared-repo: `tkt ready` → `tkt claim <id>` → work → `tkt close <id> --check-all --evidence "proof per criterion" --resolution "..."`
Discovered work: `tkt new <slug> --title "..."` (open — a separate, actionable ticket; add `--blocked-by` if it depends on current work)
Migrated work: link the destination and retire obsolete local scope with cancel.

Tag new tickets with their work stream (`--tags <stream>`) in multi-stream projects — one tag is the norm.

Agent eligibility: identify each invocation with global `--agent <lowercase-slug>` or `TKT_AGENT` (flag wins; never stored in config). identity.required=true refuses notes and claims without one. Unidentified `ready` shows unrestricted work and reports hidden restricted tickets on stderr. `claim` enforces the same policy; `claim <id> --force` is an explicit scheduling override.
Use mutually exclusive `--agents codex,claude` or `--exclude-agents antigravity` on new/batch/edit; edit with an empty value clears it. One optional signed `agents` list stores the policy: ["codex", "claude"] allows either; ["!antigravity"] excludes; omission allows everyone. Empty lists, duplicates, mixed signs and invalid lowercase slugs are errors. Tags remain work-stream scope; requires remains all-of machine capabilities. Query honors tag context and exposes policy without agent filtering.

Config/context/init text writes use atomic publication, reject linked or non-regular targets and unreadable existing text, and refuse changed preparation snapshots. New files never overwrite arrivals. These are per-file operations, not a batch transaction or external-writer lock; context --clear removes the state entry itself.

Native write nudges are explicit: tkt init --write-nudge claude|codex|both installs owned advisory config; --nudge-action check is read-only and remove removes exact owned entries while retaining inactive helper/ownership files. Ordinary init/--all leaves native hooks unchanged. Node22+ is required only for this optional helper. No trust, user settings, permissions or deny policy is changed. Detection covers Claude Edit/Write ticket paths and canonical Codex apply_patch headers only; body/spec edits remain allowed. Inspect both generated commands and helper before native trust review; helper changes may not invalidate native trust. Check proves owned config presence, not native activation. Foreign/modified/duplicate JSON is preserved by refusal; writes are atomic per-file, not a multi-file transaction.

Primary/worker roles are invocation conventions: identify each caller with --agent or TKT_AGENT; use --agents/--exclude-agents for eligibility and let identified claim record assignee. Keep tags for workstreams and requires for all-of declared machine capabilities, never agent roles. Primary oversight is not a second claim; use authorized delegation and required independent review. An explicit coordinated handoff may reopen WIP with edit --status open, update eligibility, then use claim --force to override retained ownership. Force never claims WIP; direct claim does not establish machine/dependency readiness. A primary reserves open work with assign ID... --to AGENT: status stays open, ready hides it from everyone else and only that agent can claim it without --force. unassign clears it. There is no init --role.

Lifecycle hooks are optional advisory commands configured as JSON argv arrays in hooks.on_new/on_claim/on_close (default []). Project commands execute only after separate Git-local trust: git config --local tkt.lifecycleHooks true; this approves future hook edits and linked worktrees too. Inspect trusted code and revoke trust before untrusted updates. Hooks inherit caller credentials/environment. They run after the publication attempt, never gate it; spawn/failure/timeout warnings preserve the original result. The two-second deadline terminates only the direct child, not descendants; trusted hooks must not detach. Dry-run/failed commits emit nothing, allocation retries emit only the final retained attempt, and nested hooks are suppressed. No automatic replay: inspect the consumer and explicitly replay safely, never repeat a successful mutation as a notification retry.

Use tkt open ID --list to print the web links in a ticket. Without --list it opens the first one in the user's browser.

Use tkt done --week for current done work in the inclusive last 604,800 seconds (7x24h), UTC; tkt done shows all current done work. Dates come from verified same-path/same-ID single-parent Git status transitions using recorded committer time, not body dates or file mtime. Unknown dates stay visible with a reason and null window membership; known out-of-window rows are omitted only with --week. Cancelled/reopened work is excluded. Tag context applies with a narrowing notice; --all-context bypasses it. No agent/owner/machine filtering or persisted completion field is added. JSON is one object with separate dated and unknown counts; it is not proof of acceptance quality.

History attribution is bounded: 4,096 lookups/report, 256 path commits/ticket, 32 MiB/object, 8 MiB/listing, 4,096 ticket entries/tree, 16 MiB/8,192 entries each for tree and state/blob/commit metadata payload caches, and 64 MiB history payload/report. It uses local Git with no lazy fetch/replacement objects/optional locks; unsupported read options, missing/shallow/merge/rename/ID-discontinuous/unparseable history or limits produce unknowns. Existing diagnostic/telemetry settings still apply; no tickets, index or refs are changed.

Import open GitHub issues with tkt import --github (current origin) or --repo OWNER/NAME; --label selects one source label. Preview first with --dry-run. gh owns authentication; only github.com is supported and nothing is written to GitHub. Successful extraction stays below 1,000 received objects and 10 MiB raw JSON, including skipped closed issues/PRs. Only import:github is generated as a local tag; preserve source labels and unknown fields in owned JSON snapshots. Never infer local acceptance or validation from provider checkboxes. Repeatable --validation (alias --vc, at most 16 nonempty values of 2,000 bytes each) applies the same explicit criteria to every new issue and satisfies projects requiring criteria at creation.

Imports are create-only and require a clean tracked worktree/index; unrelated untracked work is preserved. Valid existing immutable source identities are skipped without replacing local notes or lifecycle. Provider renames retain original provenance; divergent local/upstream ownership receipts require explicit reconciliation. A per-worktree allocation marker serializes new/batch/import only; coordinate other writers. Dry-run does not fetch, lock or persist. Interrupted markers require inspection, never automatic stealing. A pending import journal resumes only with the same repository, label, validation arguments and branch, using its recorded source before a new API read. Commit failure can retain staged files; push failure retains a local commit. Inspect the reported state and repeat that exact request to resume, or retry git push for a durable commit. Import is outside undo eligibility.

Append a note with tkt note ID... --append "text" (or @FILE / - for UTF-8 stdin, at most 64 KiB). Notes preserve lifecycle and existing body bytes; identify the caller with --agent or TKT_AGENT. The literal ## Resolution is reserved even inside examples. The target must be tracked and clean. Only cooperating note processes in the same worktree serialize; external editors, other mutations and other worktrees require coordination. Dry-run writes nothing. Every invocation appends: after a push fails, inspect the retained local commit and retry git push. If committing fails, inspect and explicitly finish or restore the retained note before retrying; do not append again. Note commits are outside undo receipt eligibility. Several IDs get the same note in one commit, or none do.

Explicit recovery: tkt --dry-run undo then tkt undo reverts only a clean HEAD new/claim/close carrying a versioned receipt from this build. Legacy/other operations, root/merge/rebased history and repeated undo are refused. It adds a revert commit, never resets history; push rejection keeps a local commit without automatic rebase.

new and batch name up to five tickets whose titles share enough words with the new one, open or closed, on stderr and as similar-ticket entries in JSON hints[]. A closed match means the work came back. They never block, and they miss repeats told in other words: search with query --match first. TKT_ADVICE=0 silences them.

A ticket change committed on a branch other than the default says so on stderr, and as branch{name,default} in JSON: others will not see it until that branch is merged. TKT_ADVICE=0 silences it.

Global --dry-run writes nothing, including Git refs, locks, cadence and diagnostic caches. Remote-backed previews use cached refs; final remote-dependent allocation/publication remains unresolved.

## Structured ticket plans

Check `tkt batch --help` for `--input`. Preview with `tkt -o json --dry-run batch --input plan.json` (or `-` for stdin). Use one JSON object per invocation. Keep ordinary batch flags separate.

- Create with `{"create":[{"ref":"base","slug":"base","title":"Set up","body":"Intent and verification","criteria":[{"id":"smoke","text":"Smoke test passes"}],"tags":["core"],"depends_on":[],"features":["setup@1"]}]}`. Use `@base` for a local dependency in another row, or a full existing ID. Omit the checklist from body. Drop --dry-run to allocate. Only the applied result.ids are authoritative. Retry the same request in the same checkout to recover IDs. Inspect partial writes or publication failures before retrying. Review result.pending_links separately with feat maintain. Creation never changes decisions.
- Edit with `{"head":"FULL_HEAD_SHA","edit":[{"id":"01","title":"New title","depends_on":[],"tags":["core"],"criteria":[{"id":"smoke","text":"Smoke test passes"}]}]}`. Use git rev-parse HEAD. Supply only fields being replaced. Inspect result.changes and replace --dry-run with `--review DIGEST` from result.review. Keep targets clean.
- To migrate a legacy ticket explicitly, supply criteria matching its existing validation and checklist. Reconcile divergent text and transfers first. Stable IDs follow reordering. Changed text clears the check. Managed checklists contain only generated items. Put notes under a separate heading.

# Workspace Layout

```
src/
├── main.rs          — entry point + ErrorKind enum + DomainError struct
├── cli.rs           — clap derive commands + dispatch + JSON envelope helpers
├── color.rs         — color/symbol support (NO_COLOR, --color, TKT_ASCII)
├── config.rs        — unified config cascade (user + project + env)
├── context.rs       — context state (load/save .tickets/.context)
├── telemetry.rs     — consent, session tracking, JSONL sink, rotation
├── lifecycle.rs     — trusted advisory lifecycle child invocation after publication
├── github.rs        — bounded GitHub source extraction and identity validation
├── operation_lock.rs — owned per-worktree mutation markers
├── migrate.rs       — schema detection + conversion (tk → tkt)
├── mutation.rs      — MutationContext (push-gated lifecycle for existing-ticket mutations)
├── undo.rs          — receipt-bound Git inverse planning and safe recognition
├── effects.rs       — prepared local filesystem operations with preview/apply execution
├── renumber.rs      — RenumberPlan (pure ID remapping: plan + apply)
├── audit.rs         — pure audit rules (injectable deps, no I/O)
├── core/
│   ├── mod.rs       — re-exports
│   ├── ticket.rs    — TicketFile (raw editor + typed mutations) + Ticket (typed domain)
│   └── validate.rs  — input validation (slugs, free text, IDs, enums)
├── commands/        — one file per subcommand (new, close, claim, edit, lint, doctor, etc.)
├── findings.rs      — validation rules, Finding struct, output formatting
├── transaction.rs   — GitTransaction (allocation: fetch→scan→commit→push→retry)
└── git.rs           — git subprocess wrapper (fetch, commit, push, remote scanning)
tests/
├── all.rs           — builds every test file as one program; list new files here
├── support/         — shared test setup (repository templates, race-injecting git)
├── integration.rs   — integration tests (tempdir repos, race scenarios, telemetry, debug)
└── parity/          — historical fixture inputs, exercised by Rust integration tests (no Python runner)
skills/                — cross-harness skills (deployed as copy to ~/.{kiro,codex,claude,agents}/skills/ and packaged into ~/.gemini/config/plugins/tkt/)
  tkt-core/            — agentskills.io skill: tkt CLI jobs-to-be-done + references
  tkt-orient/          — session-start: read reconciled plan, propose next pick
  tkt-work/            — execution loop: claim, verify premises, do work, close with evidence
  tkt-reconcile/       — session-end: make tickets current, re-sequence the plan
.claude-plugin/plugin.json — primary plugin manifest (`skills: ["./skills"]`); `tools/deploy.mjs` generates Antigravity (`dist/agy-plugin/plugin.json`) and DSH manifests from it
GLOSSARY.md   — project glossary
.tickets/            — tkt's own tickets (dogfooding)
.references/         — cloned reference repos (gitignored)
TELEMETRY.md         — transparency document for telemetry collection
```

See the [reference inventory and clone commands](../../../.references/README.md).

`assets/native-write-nudge.mjs` is the embedded optional Node helper for explicit native config generation; `commands/native_nudge.rs` owns its configuration and preservation policy. The helper is included in the source crate payload and is not installed by ordinary init or workflow plugin deployment.

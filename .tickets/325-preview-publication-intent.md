---
id: "325"
title: "Report local-only publication accurately in ticket previews"
status: done
blocked_by: []
validation_criteria:
  - "Compare new dry-run output to actual effects for disabled, local and shared configurations."
  - "Prove previews leave worktree, index, refs and remote intact. Audit sibling messages and preserve structured output."
tags: ["stream:quality", "kind:bug"]
assignee: "codex"
---
## What to build

Confirmed during #321 on 0.4.0 (1ae929d). In a fresh main repo with no remote and [push] enabled=false, run tkt --dry-run new follow-up --title Follow --blocked-by 01 with existing 01 and 02. It prints 'Would commit and push'. The corresponding real invocation in an isolated clone reports 'local only'. The unconditional human message in src/commands/new.rs:240 misled both Claude pilots. Check related preview messages for the same assumption. Preserve dry-run isolation and unresolved remote outcomes.

## Acceptance criteria

- [x] Distinguish local and remote publication intent in human previews.
- [x] Cover disabled pushes, --no-push, no remote and a shared disposable remote without preview mutations.

## Resolution (2026-12-20)

Fixed six human previews in 84802fc, installed fresh release CLI, and published evidence in 6312800. Retain pilot fixtures and runner until the Claude follow-up. No plugin or Antigravity changes.

### Verification
1. ✓ Compare new dry-run output to actual effects for disabled, local and shared configurations. — "preview_publication_matches_actual_push_policy passed for disabled, no remote, --no-push and shared remote. Both Codex previews confirmed local-only output and provisional 03 on installed 84802fc."
2. ✓ Prove previews leave worktree, index, refs and remote intact. Audit sibling messages and preserve structured output. — "RUST_TEST_THREADS=4 mise run check passed formatting, Clippy, 560 Rust and 58 Node tests after a transient Windows linked import failure. One Node link skip and one ignored Rust subprocess entry point. Verified worktree, index, refs, remote, quiet JSON and all six preview commands."

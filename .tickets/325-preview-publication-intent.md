---
id: "325"
title: "Report local-only publication accurately in ticket previews"
status: in_progress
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

- [ ] Distinguish local and remote publication intent in human previews.
- [ ] Cover disabled pushes, --no-push, no remote and a shared disposable remote without preview mutations.
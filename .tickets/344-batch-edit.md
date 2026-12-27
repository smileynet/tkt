---
id: "344"
title: "T03 - Preview and apply guarded multi-ticket edits"
status: done
blocked_by: ["343"]
validation_criteria:
  - "Preview coordinated edits to existing tickets and check expected revisions and the final dependency graph."
  - "Reject a stale or invalid set as a unit and keep unrelated prose and staged work intact."
tags: ["studio-workflow"]
assignee: "codex"
---
## Intent

Preview and apply guarded multi-ticket edits.

## Acceptance criteria

- [x] Preview coordinated edits to existing tickets and check expected revisions and the final dependency graph.
- [x] Reject a stale or invalid set as a unit and keep unrelated prose and staged work intact.

## Verification

Record the candidate, command, observed result and remaining gaps. Use isolated fixtures.

## Resolution (2026-12-27)

e8bd06c on Windows. 612d39d. cargo test --locked and node tools/check-tools.mjs with release fixtures passed (one platform skip).

### Verification
1. ✓ Preview coordinated edits to existing tickets and check expected revisions and the final dependency graph. — "Reversed two dependencies together. Rejected cycles, wrong review digest and stale HEAD."
2. ✓ Reject a stale or invalid set as a unit and keep unrelated prose and staged work intact. — "Refused dirty targets. Prose and an unrelated staged file survived publication."

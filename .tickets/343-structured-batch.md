---
id: "343"
title: "T02 - Create heterogeneous ticket graphs in one operation"
status: in_progress
blocked_by: ["342"]
validation_criteria:
  - "Preview local references, titles, bodies, tags, criteria and dependencies. Reject conflicts or cycles before writing."
  - "Return actual IDs and pending feature link requests. A retry must not duplicate work."
tags: ["studio-workflow"]
assignee: "codex"
---
## Intent

Create heterogeneous ticket graphs in one operation.

## Acceptance criteria

- [ ] Preview local references, titles, bodies, tags, criteria and dependencies. Reject conflicts or cycles before writing.
- [ ] Return actual IDs and pending feature link requests. A retry must not duplicate work.

## Verification

Record the candidate, command, observed result and remaining gaps. Use isolated fixtures.

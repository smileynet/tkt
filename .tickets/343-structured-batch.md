---
id: "343"
title: "T02 - Create heterogeneous ticket graphs in one operation"
status: done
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

- [x] Preview local references, titles, bodies, tags, criteria and dependencies. Reject conflicts or cycles before writing.
- [x] Return actual IDs and pending feature link requests. A retry must not duplicate work.

## Verification

Record the candidate, command, observed result and remaining gaps. Use isolated fixtures.

## Resolution (2026-12-27)

8e382cf on Windows. 612d39d. cargo test --locked and release binary cross-tool rehearsal passed.

### Verification
1. ✓ Preview local references, titles, bodies, tags, criteria and dependencies. Reject conflicts or cycles before writing. — "Forward references resolved, cycles and duplicate criterion IDs rejected before writes."
2. ✓ Return actual IDs and pending feature link requests. A retry must not duplicate work. — "Applied pending links via feat maintain, read back linked origin and replayed the original request without another commit."

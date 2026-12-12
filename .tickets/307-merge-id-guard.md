---
id: "307"
title: "Detect duplicate ticket numbers on proposed merges"
status: done
blocked_by: ["306"]
validation_criteria:
  - "Reject numeric aliases and competing same-path creation and preserve valid updates."
tags: ["stream:tooling", "kind:enhancement"]
---
## Source
Owner-approved ticket allocation waves, December 12, 2026. See tkt #306 and the ticket-number-allocation proposal.

## Acceptance criteria
- [x] Reject numeric aliases and competing same-path creation and preserve valid updates.

## Resolution (2026-12-12)

done: Added merge tree check and workflow

### Verification
1. ✓ Reject numeric aliases and competing same-path creation and preserve valid updates. — "node --test tools/check-ticket-merge.test.mjs passed"

---
id: "310"
title: "Reserve ranges for batch and GitHub import"
status: done
blocked_by: ["309"]
validation_criteria:
  - "Allocate in input order and preserve import identity, skips and retries."
tags: ["stream:tooling", "kind:enhancement"]
---
## Source
Owner-approved ticket allocation waves, December 12, 2026. See tkt #306 and the ticket-number-allocation proposal.

## Acceptance criteria
- [x] Allocate in input order and preserve import identity, skips and retries.

## Resolution (2026-12-12)

done: Reserve only eligible imports and ordered batches

### Verification
1. ✓ Allocate in input order and preserve import identity, skips and retries. — "reservation_range and reservation_skips_existing_imports passed with no allocation on replay"

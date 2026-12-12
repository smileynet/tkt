---
id: "308"
title: "Reserve ticket numbers on a shared Git branch"
status: done
blocked_by: ["307"]
validation_criteria:
  - "Demonstrate distinct numbers across independent tracked branches with no implicit main changes."
tags: ["stream:tooling", "kind:enhancement"]
---
## Source
Owner-approved ticket allocation waves, December 12, 2026. See tkt #306 and the ticket-number-allocation proposal.

## Acceptance criteria
- [x] Demonstrate distinct numbers across independent tracked branches with no implicit main changes.

## Resolution (2026-12-12)

done: Added explicit shared ledger initialization and opt-in reservations

### Verification
1. ✓ Demonstrate distinct numbers across independent tracked branches with no implicit main changes. — "reservation_concurrent_clones passed with 20 writers, IDs 11 through 30 and unchanged main"

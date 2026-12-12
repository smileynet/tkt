---
id: "309"
title: "Recover interrupted reservations without reusing numbers"
status: done
blocked_by: ["308"]
validation_criteria:
  - "Recover lost acknowledgements and committed tickets without a second reservation."
tags: ["stream:tooling", "kind:enhancement"]
---
## Source
Owner-approved ticket allocation waves, December 12, 2026. See tkt #306 and the ticket-number-allocation proposal.

## Acceptance criteria
- [x] Recover lost acknowledgements and committed tickets without a second reservation.

## Resolution (2026-12-12)

done: Recover by request key and keep committed tickets intact when clearing stale journals

### Verification
1. ✓ Recover lost acknowledgements and committed tickets without a second reservation. — "reservation_replay passed after interruption, changed request and stale journal at committed HEAD"

---
id: "314"
title: "Bind proposed ticket identities to reservation records and route Git writes through plans"
status: done
blocked_by: []
validation_criteria:
  - "Reject unmatched IDs in reserve mode and exercise preview-safe Git effects."
tags: ["stream:tooling"]
spec: "docs/agents/ticket-number-allocation.md"
---
## Source

Review of the approved allocation plan identified a missing merge check for older writers. Route Git and file writes through the effects dispatcher.

## Acceptance criteria

- [x] Reject unmatched IDs in reserve mode and exercise preview-safe Git effects.

## Resolution (2026-12-12)

done: Verify ordered identity digests and creation trailers and dispatch ledger writes through effects

### Verification
1. ✓ Reject unmatched IDs in reserve mode and exercise preview-safe Git effects. — "mise run check:release passed with 555 Rust tests and 63 tooling tests. Three merge checks passed. A real merge accepted 20, 21 and 22 then rejected unreserved 23."

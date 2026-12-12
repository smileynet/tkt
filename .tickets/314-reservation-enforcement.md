---
id: "314"
title: "Bind proposed ticket identities to reservation records and route Git writes through plans"
status: in_progress
blocked_by: []
validation_criteria:
  - "Reject unmatched IDs in reserve mode and exercise preview-safe Git effects."
tags: ["stream:tooling"]
spec: "docs/agents/ticket-number-allocation.md"
---
## Source

Review of the approved allocation plan identified a missing merge check for older writers. Route Git and file writes through the effects dispatcher.

## Acceptance criteria

- [ ] Reject unmatched IDs in reserve mode and exercise preview-safe Git effects.
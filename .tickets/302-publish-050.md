---
id: "302"
title: "Publish and verify tkt 0.5.0"
status: cancelled
blocked_by: ["301"]
validation_criteria:
  - "After approved staging, verify tag, crates.io, GitHub assets, stable promotion and installation from published channels."
tags: ["stream:tooling"]
---
## Source
Owner-approved tkt 0.5.0 release follow-up, 2026-12-12. See grey-matter release contract and docs/plan.md.

## Acceptance criteria
- [ ] After approved staging, verify tag, crates.io, GitHub assets, stable promotion and installation from published channels.

## Note — 2026-12-12

By: anonymous

<!-- tkt-note:v1 95074-1797094686238934000 -->
Blocked by #301. The draft branch is not a publication input. Plan against a reviewed index and verify current registry, tag, artifact retention and stable refs before the publish workflow. The sealed Actions artifact expires 2027-03-12 unless removed earlier.

## Cancellation

- Reason: superseded
- By: 313
- Note: Owner, 2026-12-25: drop 0.5.0 and go straight to 0.6.0. 0.5.0 was never published. Channel checks after publication move to 313.
- Date: 2026-12-25

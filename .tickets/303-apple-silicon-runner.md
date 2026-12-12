---
id: "303"
title: "Restore Apple Silicon staging on a supported macOS runner"
status: done
blocked_by: []
validation_criteria:
  - "Verify cargo-dist selects macos-15 for arm64 and preserves all five targets."
tags: ["stream:tooling"]
---
## Source
Owner-approved tkt 0.5.0 release follow-up, 2026-12-12. See grey-matter release contract and docs/plan.md.

## Acceptance criteria
- [x] Verify cargo-dist selects macos-15 for arm64 and preserves all five targets.

## Resolution (2026-12-12)

done: moved the Apple Silicon build to macos-15, retaining macos-15-intel and the other three targets.

### Verification
1. ✓ Verify cargo-dist selects macos-15 for arm64 and preserves all five targets. — "Run 48997664650 rejected macos-14-arm64-us-default. cargo-dist 0.32.0 plan regression proves both Mac selections and all five target triples. 62 tooling and 548 Rust tests passed."

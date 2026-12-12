---
id: "298"
title: "Sync shared release entry points and correct Kimi update instructions"
status: done
blocked_by: []
validation_criteria:
  - "Verify matching release tools, symlink dry run, package tests and explicit Kimi Update guidance."
tags: ["stream:tooling"]
---
## Source
Owner-approved tkt 0.5.0 release follow-up, 2026-12-12. See grey-matter release contract and docs/plan.md.

## Acceptance criteria
- [x] Verify matching release tools, symlink dry run, package tests and explicit Kimi Update guidance.

## Resolution (2026-12-12)

done: synced canonical release scripts with symlink handling and clarified Kimi registration, Update and fresh-session limits.

### Verification
1. ✓ Verify matching release tools, symlink dry run, package tests and explicit Kimi Update guidance. — "mise run check:release passed, including packaging fixtures, fmt, clippy and Rust tests. All 22 vendor files matched. Alias dry-run returned JSON."

---
id: "305"
title: "Verify declared runtime assets during crate sealing"
status: done
blocked_by: []
validation_criteria:
  - "Check both runtime assets against reviewed bytes and reject missing, changed or undeclared files."
tags: ["stream:tooling"]
---
## Source
Owner-approved tkt 0.5.0 release follow-up, 2026-12-12. See grey-matter release contract and docs/plan.md.

## Acceptance criteria
- [x] Check both runtime assets against reviewed bytes and reject missing, changed or undeclared files.

## Resolution (2026-12-12)

done: accepted the two bundled hook files exactly once and matched their digests to the candidate. Kept all other asset paths excluded.

### Verification
1. ✓ Check both runtime assets against reviewed bytes and reject missing, changed or undeclared files. — "Reproduced failure in fixture, all 8 seal tests now pass. Tested altered, missing, foreign and duplicate assets. Actual 70-file 0.5.0 Cargo crate passed local seal with fixture binaries. Full check passed."

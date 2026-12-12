---
id: "304"
title: "Handle Kimi explicitly in shared native verification"
status: done
blocked_by: []
validation_criteria:
  - "Require Kimi-specific evidence without invoking an undefined binary or the agy fallback. Keep live gates pending when unavailable."
tags: ["stream:tooling"]
---
## Source
Owner-approved tkt 0.5.0 release follow-up, 2026-12-12. See grey-matter release contract and docs/plan.md.

## Acceptance criteria
- [x] Require Kimi-specific evidence without invoking an undefined binary or the agy fallback. Keep live gates pending when unavailable.

## Resolution (2026-12-12)

done: synced explicit Kimi package validation with grey-matter #304. Live installation and upgrades remain separate.

### Verification
1. ✓ Require Kimi-specific evidence without invoking an undefined binary or the agy fallback. Keep live gates pending when unavailable. — "22 shared files match. All 62 tooling tests passed and grey-matter covered missing, failed and successful validator fixtures. Live Kimi unavailable until 2026-12-20."

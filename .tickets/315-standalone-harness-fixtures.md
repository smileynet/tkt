---
id: "315"
title: "Freeze standalone skill routing and compatibility fixtures"
status: done
blocked_by: []
spec: "docs/agents/harness-alignment.md"
validation_criteria: 
  - "Record actual executable path, version and revision for installed 0.4.0, pinned 0.5.0 candidate and current main. Pin four skill names, policies, hook config and resources. Label unavailable and unsupported cells separately without replacing a missing candidate."
  - "Cover names-only and description-visible routing for help, proposal, execution and reconciliation. Read-only and preview cases assert no durable writes. Distinguish offline catalog tests from observed routing."
  - "Demonstrate a missing roles reference, duplicate installation, wrong root and stale cache are detected against the expected package. Synthetic scorer rejects mixed, contaminated and incomplete pairs."
tags: ["stream:quality", "triage:ready-for-agent", "kind:enhancement"]
assignee: "codex"
---
## What to build

Build an offline baseline for all four skills. Test them without any companion pack, then add co-installation cases. Keep this stage free of live installs and model calls. See the [reviewed alignment plan](../docs/agents/harness-alignment.md) for the originating audit, boundaries and verification protocol.

## Acceptance criteria

- [x] Record actual executable path, version and revision for installed 0.4.0, pinned 0.5.0 candidate and current main. Pin four skill names, policies, hook config and resources. Label unavailable and unsupported cells separately without replacing a missing candidate.
- [x] Cover names-only and description-visible routing for help, proposal, execution and reconciliation. Read-only and preview cases assert no durable writes. Distinguish offline catalog tests from observed routing.
- [x] Demonstrate a missing roles reference, duplicate installation, wrong root and stale cache are detected against the expected package. Synthetic scorer rejects mixed, contaminated and incomplete pairs.

## Resolution (2026-12-18)

Added isolated workflow fixtures and pinned executable evidence in 7659502.

### Verification
1. ✓ Record actual executable path, version and revision for installed 0.4.0, pinned 0.5.0 candidate and current main. Pin four skill names, policies, hook config and resources. Label unavailable and unsupported cells separately without replacing a missing candidate. — "docs/evidence/workflow-baseline-315.md records installed af88223 and optimized 5cf6005. Candidate executable unavailable, debug startup failed. Four skills, policies, resources and hooks checked."
2. ✓ Cover names-only and description-visible routing for help, proposal, execution and reconciliation. Read-only and preview cases assert no durable writes. Distinguish offline catalog tests from observed routing. — "8/8 workflow cases passed with installed CLI. Main release build passed real read and dry-run tree equality in node tools/check-tools.mjs. Catalog cases are offline only."
3. ✓ Demonstrate a missing roles reference, duplicate installation, wrong root and stale cache are detected against the expected package. Synthetic scorer rejects mixed, contaminated and incomplete pairs. — "Negative package and scoring fixtures passed. 65 tooling tests passed, 1 unrelated relative-link migration case skipped on Windows."

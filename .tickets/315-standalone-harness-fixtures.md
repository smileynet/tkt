---
id: "315"
title: "Freeze standalone skill routing and compatibility fixtures"
status: open
blocked_by: []
spec: "docs/agents/harness-alignment.md"
validation_criteria:
  - "Pin executable, capabilities, four skill names, invocation metadata, hook configuration and expected resources per target. Include installed 0.4.0 and a source capability fixture."
  - "Cover names-only and description-visible routing for help, proposal, execution and reconciliation. Read-only and preview cases assert no durable writes. Distinguish offline catalog tests from observed routing."
  - "Demonstrate a missing roles reference, duplicate installation, wrong root and stale cache are detected against the expected package. Synthetic scorer rejects mixed, contaminated and incomplete pairs."
tags: ["stream:quality", "triage:ready-for-agent", "kind:enhancement"]
---
## What to build

Build an offline baseline for all four skills. Test them without any companion pack, then add co-installation cases. Keep this stage free of live installs and model calls. See the [reviewed alignment plan](../docs/agents/harness-alignment.md) for the originating audit, boundaries and verification protocol.

## Acceptance criteria

- [ ] Pin executable, capabilities, four skill names, invocation metadata, hook configuration and expected resources per target. Include installed 0.4.0 and a source capability fixture.
- [ ] Cover names-only and description-visible routing for help, proposal, execution and reconciliation. Read-only and preview cases assert no durable writes. Distinguish offline catalog tests from observed routing.
- [ ] Demonstrate a missing roles reference, duplicate installation, wrong root and stale cache are detected against the expected package. Synthetic scorer rejects mixed, contaminated and incomplete pairs.
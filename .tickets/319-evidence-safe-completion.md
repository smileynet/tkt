---
id: "319"
title: "Distinguish verified closure from retirement, progress and historical warnings"
status: in_progress
blocked_by: ["315"]
spec: "docs/agents/harness-alignment.md"
validation_criteria:
  - "Codex, Claude, Antigravity and unattributed unconfirmed reports get the same independent verification. Record the actual reporter and confirmed, rejected or obsolete disposition."
  - "Test strict and warning policies with unequal checkbox and validation counts. Require evidence tied to the tested revision and matching criterion. Pending jobs, stale checks and progress cannot prove completion."
  - "For superseded work use retirement. No cleanup close for historical warnings. Verify strict closure and interrupted retries from a second clone. Separate local-only outcomes from publication and prevent duplicates."
tags: ["stream:guidance", "triage:ready-for-agent", "kind:enhancement"]
assignee: "codex"
---
## What to build

Align completion examples across the four skills, initiation guidance and native rules with project policy and ADR 0004. Apply unconfirmed-finding checks to all reporters. See the [reviewed alignment plan](../docs/agents/harness-alignment.md) for the originating audit, boundaries and verification protocol.

## Acceptance criteria

- [ ] Codex, Claude, Antigravity and unattributed unconfirmed reports get the same independent verification. Record the actual reporter and confirmed, rejected or obsolete disposition.
- [ ] Test strict and warning policies with unequal checkbox and validation counts. Require evidence tied to the tested revision and matching criterion. Pending jobs, stale checks and progress cannot prove completion.
- [ ] For superseded work use retirement. No cleanup close for historical warnings. Verify strict closure and interrupted retries from a second clone. Separate local-only outcomes from publication and prevent duplicates.
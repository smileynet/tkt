---
id: "319"
title: "Distinguish verified closure from retirement, progress and historical warnings"
status: done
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

- [x] Codex, Claude, Antigravity and unattributed unconfirmed reports get the same independent verification. Record the actual reporter and confirmed, rejected or obsolete disposition.
- [x] Test strict and warning policies with unequal checkbox and validation counts. Require evidence tied to the tested revision and matching criterion. Pending jobs, stale checks and progress cannot prove completion.
- [x] For superseded work use retirement. No cleanup close for historical warnings. Verify strict closure and interrupted retries from a second clone. Separate local-only outcomes from publication and prevent duplicates.

## Resolution (2026-12-19)

8de6b9c aligns skills, rules and init guidance. Workflow validation complete. Full Rust gate remains red on existing #323 and #322. Kept shared target cache for ongoing debugging. No installed CLI replacement.

### Verification
1. ✓ Codex, Claude, Antigravity and unattributed unconfirmed reports get the same independent verification. Record the actual reporter and confirmed, rejected or obsolete disposition. — "All sources require independent verification and attributed disposition. Node workflow fixtures passed on af88223 and 5cf6005. No model behavior inferred."
2. ✓ Test strict and warning policies with unequal checkbox and validation counts. Require evidence tied to the tested revision and matching criterion. Pending jobs, stale checks and progress cannot prove completion. — "Strict and warn modes tested one checkbox, two validation criteria and revision-specific evidence. mise run check retry passed 75 Node tests, one Windows link skip. fmt passed. Clippy rejected unchanged src/reservation.rs:288 (#323)."
3. ✓ For superseded work use retirement. No cleanup close for historical warnings. Verify strict closure and interrupted retries from a second clone. Separate local-only outcomes from publication and prevent duplicates. — "Second clone verified single published closure after rejection, exact evidence and separate cancellation. cargo test passed 219 unit tests then 8 CLI startup overflows (#322). With profile.test.package.tkt.opt-level=1 all 8 transfer, 4 init and 27 related consumer tests passed."

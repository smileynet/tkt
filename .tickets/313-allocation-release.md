---
id: "313"
title: "Verify allocation rollout and release tkt 0.6.0"
status: open
blocked_by: ["312"]
validation_criteria:
  - "Verify concurrency and installation, then stage and publish after the predecessor and all gates pass."
tags: ["stream:tooling", "kind:enhancement"]
---
## Source
Owner-approved ticket allocation waves, December 12, 2026. See tkt #306 and the ticket-number-allocation proposal.

## Acceptance criteria
- [ ] Verify concurrency and installation, then stage and publish after the predecessor and all gates pass.

## Note — 2026-12-12

By: anonymous

<!-- tkt-note:v1 21968-1797099506602693000 -->
Development ac4ec1b passed 555 Rust tests and 63 tooling tests plus three merge tests. A mixed run with 20 independent branches published 27 distinct IDs, including seven simulated GitHub imports. See docs/agents/ticket-number-allocation.md. Release planning dry-run passed for 0.6.0. Await 302, native verification, protected ledger and required merge check rehearsal before rollout. Keep creation serialized until all clients upgrade.

## Note — 2026-12-25

By: claude

<!-- tkt-note:v1 68400-1798214872055306700 -->
0.5.0 is dropped (owner, 2026-12-25), so this ticket covers the first release after 0.4.0. Checks carried over from 300-302, all to be run fresh on the 0.6.0 candidate: native verification on a host that allows it (macOS sandbox and loopback were refused before), the Kimi package validator, clean install and upgrade from 0.4.0, five-target build, carrier audit, then staging and the published channels. No 0.5.0 receipt counts as proof.

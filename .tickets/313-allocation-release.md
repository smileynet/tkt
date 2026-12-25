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

## Note — 2026-12-25

By: claude

<!-- tkt-note:v1 81416-1798217371044180400 -->
0.6.0 local draft, 2026-12-25: commit b8f2248f3d3ce42664b729ade7bd3beaee2f2ca5 from main 9cefd0e, branch codex/release-tkt-0.6.0-9cefd0e8, not pushed, tagged or staged. Files and logs: D:/code/tkt-release-0.6.0.
Passed on Windows x64: product gate (580 Rust tests, 1 ignored helper; 80 tooling tests, 7 skipped), then 15 of 15 workflow fixtures against the candidate exe, which covers six of the seven skips. Codex 0.179.0, Claude Code 2.1.347 and Antigravity 1.6.4 install and load their packages in throwaway homes. The feat session reports tests/paired.py and its live tracker test pass with this exe.
Still open: Kimi package check (validator not on this PC), upgrade from 0.4.0, macOS and Linux native checks, five-target build, carrier audit, reservation rollout checks, staging, publication.

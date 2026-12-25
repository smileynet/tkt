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

## Note — 2026-12-25

By: claude

<!-- tkt-note:v1 63916-1798220340008343300 -->
2026-12-25, candidate b8f2248 (branch now on GitHub; not tagged or published).
Hosted build: https://github.com/smileynet/tkt/actions/runs/51822351340 attempt 1 passed for all five targets. Sealed artifact 17863360955, digest sha256:9d5aae6527f13b2156613c9a75d40f64ee66dac0f058eb4de06a0d44880bba66, seal sha256 88504615a2b4cc9ddbc58fde7e6775626275eae63e2fde1fdcadbe323b179358, expires 2027-03-25. All 16 listed files match their hashes. Copy: D:/code/tkt-release-0.6.0/stage-51822351340.
Upgrade from 0.4.0 on Windows x64, with 0.4.0 built from tag v0.4.0 and throwaway projects: ticket IDs and every existing field unchanged on a 5-ticket project and on this repo's 205 tickets at v0.4.0; reads changed no files; edit, claim, close, note, assign, cancel and plan repair worked on the old project; 0.4.0 user settings were read; init --write refreshed the old AGENTS.md block, kept text around it, and a repeat run changed nothing.
Differences an upgrader can hit, not found in the changelog: (1) 0.4.0 cannot read a ticket cancelled by 0.6.0: it skips it with a warning and its validate fails, so everyone on a project should upgrade together. (2) validate --strict on the 205 tickets went from pass to fail (13 dangling-body-reference, 6 missing-resolution). (3) An invalid setting such as priority.warn_unknown=maybe, which 0.4.0 accepted, now stops commands until fixed. (4) On Windows, Git Bash copies the 0.4.0 skill folders instead of linking them by default, so migrate-legacy-skills safely removes nothing and those copies need removing by hand; with real links it removed all three.
Still open: Kimi package check, native plugin checks and upgrade on macOS and Linux, installer scripts, carrier audit, reservation rollout checks, staging, publication.

## Note — 2026-12-25

By: claude

<!-- tkt-note:v1 83548-1798220358885580700 -->
2026-12-25: the hosted Linux x86_64 build (b8f2248) also ran in WSL Ubuntu on the project started with 0.4.0: validate and query read all 8 tickets, and new, claim and close worked. macOS and Linux arm64 builds have not been run.

## Note — 2026-12-25

By: claude

<!-- tkt-note:v1 88288-1798221520678472400 -->
2026-12-25: candidate f00fedf16b540135174b9ded37a5b9a7d220eb80 replaces b8f2248. It adds the four 0.4.0 upgrade notes to README and CHANGELOG; no source, dependency, skill or tool changes. Source main 46eda41, branch codex/release-tkt-0.6.0-46eda414 on GitHub, not tagged or published. Files and logs: D:/code/tkt-release-0.6.0-02.
Windows x64: product gate passed (580 Rust tests, 1 ignored helper; 80 tooling tests, 7 skipped); 15 of 15 workflow fixtures passed with the candidate exe; Codex 0.179.0, Claude Code 2.1.347 and Antigravity 1.6.4 packages install and load. The native run is marked fail only because the Kimi validator is not on this PC.
Hosted build: https://github.com/smileynet/tkt/actions/runs/51824468314 attempt 1 passed for all five targets. Sealed artifact 17864111137, digest sha256:8b0f03b45790f7af36f979882481b1e2d9cf6693394f67f739c7d8be25db7b00, seal sha256 af751af96218df6bdfd148849e8de617522ea692ebea1f5ef79c1e07875a526e, expires 2027-03-25. All 16 files match.
Installers, served locally into throwaway homes: install, reinstall, TKT_INSTALL_DIR, TKT_UNMANAGED_INSTALL and a missing download behaved correctly in PowerShell 5 and 7 (b8f2248 files; the f00fedf script is identical) and in WSL Ubuntu x64 (f00fedf files). PATH setup was tested in a real Linux login shell and, on Windows, with a copy of the script pointed at a stand-in registry key.
Gap: tkt-installer.ps1 (cargo-dist 0.32.0) has no checksum check. It installed a deliberately altered zip and exited 0; the shell installer refused an altered archive. The owner has not yet decided whether this blocks 0.6.0.
Still open: feat retest on f00fedf, Kimi package check, macOS and Linux arm64 runs, native plugin checks off Windows, the real download address, carrier audit, reservation rollout checks, staging, publication.

## Note — 2026-12-25

By: claude

<!-- tkt-note:v1 61968-1798221568660494000 -->
2026-12-25: the feat session reports its retest of f00fedf (exe sha256 bd64d1ea01d78d60ef9d0ea2370e374efcd76f61122b07d33881af4990c6a987) passed on Windows x64: tests/paired.py with the installed feat 0.7.1, the live tracker test with a feat 0.8.0 build, and feat 0.8.0 reading a cancelled ticket. Not covered: paired.py with feat 0.8.0 (needs it installed, after this release), macOS, Linux, and the optional Rack Shift part.

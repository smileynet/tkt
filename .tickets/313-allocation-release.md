---
id: "313"
title: "Verify allocation rollout and release tkt 0.6.0"
status: done
blocked_by: ["312"]
validation_criteria:
  - "Verify concurrency and installation, then stage and publish after the predecessor and all gates pass."
tags: ["stream:tooling", "kind:enhancement"]
---
## Source
Owner-approved ticket allocation waves, December 12, 2026. See tkt #306 and the ticket-number-allocation proposal.

## Acceptance criteria
- [x] Verify concurrency and installation, then stage and publish after the predecessor and all gates pass.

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

## Note — 2026-12-25

By: claude

<!-- tkt-note:v1 52752-1798223284107122900 -->
2026-12-25, checks on the owner's machines with f00fedf unless stated.
macOS 27.2.1 arm64: 577 Rust tests passed, 1 ignored; 73 tooling tests passed, 6 skipped; clippy clean. Codex 0.177.4 and Claude Code 2.1.347 packages install and load inside the loopback-only sandbox.
Ubuntu 26.04.1 x64: 576 Rust tests passed plus the one that first failed: mise's cargo shim put a broken node shim first, and it passed with the real cargo and node on PATH. 73 tooling tests passed, 6 skipped, using the dist binary from our own hosted run. Codex 0.172.0 and Claude Code 2.1.358 packages install and load.
Linux arm64 hosted build ran under qemu in an Ubuntu 24.04 container: init, new, claim, close, cancel, query and validate worked.
Antigravity was not checked on either machine: both lack ~/.config/grey-matter/antigravity.json, the owner's personal or work classification, and the check refuses to guess.
Windows installer gap fixed on main in cc49dda: the hosted build now adds a checksum check before sealing and refuses to seal without it. Tested with the f00fedf zip in PowerShell 5 and 7: the real zip installs, an altered one is refused and nothing is installed. The new workflow step has not run on GitHub yet.
Reservations, f00fedf on Windows with local bare repositories: 24 clones created 48 tickets at once with 48 distinct contiguous numbers (11-58), main unmoved, 6.1-32.9 s per writer. Also correct: refused ledger write then retry, server connection killed after accepting (one range used), refused branch push (commit kept locally), no-push, preview, offline, single-branch clone, non-main default, fork numbering from the parent, and a deleted ledger (refused, not recreated). A 0.4.0 client ignores reservations and created 01; the merge check refused that branch. After a refused branch push and a manual git push, the local marker must be cleared with tkt allocation --abandon KEY, as documented. Not rehearsed on GitHub: branch protection and the required merge check. No production ledger was created.
Kimi is deferred by the owner until after 0.6.0, see 336.
New local draft 93c79fa02ef8e79b8c2187348fbab4234b5a7e2f from main 9f1b7c2 (D:/code/tkt-release-0.6.0-03) contains the installer fix; src, skills and dependencies match f00fedf. Windows product gate passed: 580 Rust tests, 81 tooling tests, 7 skipped; Codex, Claude Code and Antigravity packages load. Not pushed or built on GitHub.
Still open: hosted build of 93c79fa, installer and 0.4.0 upgrade on macOS and Ubuntu 26.04, running the two macOS builds, carrier audit, staging, publication.

## Note — 2026-12-25

By: claude

<!-- tkt-note:v1 26276-1798227353985100200 -->
2026-12-25: candidate 93c79fa02ef8e79b8c2187348fbab4234b5a7e2f, branch codex/release-tkt-0.6.0-9f1b7c2d, is on GitHub; not tagged, staged or published.
Hosted build: https://github.com/smileynet/tkt/actions/runs/51836647190 attempt 1 passed for all five targets. Sealed artifact 17867583885, digest sha256:6256cdc86204b489257f1d49d476e36b714405cd86dc2fdc89e130b8452a4fbc, seal sha256 f71b85d8e1cdf8d34c41174bb9276737a31687402022db484779eb836c679358, expires 2027-03-25. All 16 files match. Copy: D:/code/tkt-release-0.6.0-03/stage-51836647190.
Windows installer from this build, PowerShell 5 and 7: installs the real zip, refuses an altered one and installs nothing.
Shell installer from this build on macOS 27.2.1 and Ubuntu 26.04, served locally into throwaway homes: install, reinstall, TKT_INSTALL_DIR and TKT_UNMANAGED_INSTALL work; a missing or altered download is refused; bash and zsh find tkt afterwards.
Upgrade from the published 0.4.0 downloads on macOS arm64, macOS x64 (Rosetta) and Ubuntu x64: IDs and existing fields unchanged on a four-ticket project, reads changed no files, and claim, close, new, cancel, note and init --write worked. The macOS arm64 binary has a valid signature; the x64 one is unsigned but ran.
Real shell profiles, git config and installed tkt were unchanged on both machines.
Still open: feat retest on this build, Antigravity check on macOS and Linux (needs the owner's machine setting), GitHub rehearsal of ledger protection and the required merge check, the real download address, carrier audit, staging, publication. Kimi is deferred, see 336.

## Note — 2026-12-25

By: claude

<!-- tkt-note:v1 80788-1798227427413203000 -->
2026-12-25: the feat session reports that the hosted Windows build of 93c79fa (exe sha256 869b2c33e9fa851b383819623c38b7d7df7e0b9860b05bd36a7571c4293d883c) passed on Windows x64: tests/paired.py with the installed feat 0.7.1, the live tracker test with a feat 0.8.0 build, and feat 0.8.0 reading a cancelled ticket. It needs no further run if this same file is published. Not covered: paired.py with feat 0.8.0 (after this release), macOS, Linux, and the optional Rack Shift part.

## Note — 2026-12-25

By: claude

<!-- tkt-note:v1 82188-1798227619658425800 -->
2026-12-25: the grey-matter session aligned its skills and release docs with 0.6.0 (grey-matter 320, commit fec1ad7 on its main) and reports no blocking tkt bugs. It tested f00fedf, not 93c79fa; src, skills and dependencies are the same. verify-tkt-usage passed with 0 findings. Its reopened-owner suggestion is filed as a backlog ticket; quiet init printing the snippet is documented behaviour.

## Note — 2026-12-25

By: claude

<!-- tkt-note:v1 69388-1798233093318125300 -->
Owner decision, 2026-12-25: asked which of 90, 147, 184, 269, 270 and 288 must ship in 0.6.0, the owner answered 'Add #90'. The other five wait until after 0.6.0, with the follow-ups 336, 338, 339 and 340. Through the feat session the owner also chose that tkt accept any compatible feat, including 0.8.0.

## Note — 2026-12-25

By: claude

<!-- tkt-note:v1 27368-1798234635645885500 -->
tkt 0.6.0 is staged, 2026-12-25. Nothing is published; that needs the owner's word.

- Candidate 5da6c489ff66530b0721e6f5fa289ba4cc5b765a, branch codex/release-tkt-0.6.0-3c8a1a54, build run 51850169938.
- Review commit b4578643d547727ee9b2acc7eb9dc69e7ecfa2fd on codex/stage-tkt-060-20261225 in smileynet/grey-matter, folder docs/agents/releases/20261225.
- Tests: Windows 594, macOS 588, Linux 588 passed, none failed. All four plugin packages, the installers and the 0.4.0 upgrade passed.
- The feat session passed this candidate with feat 0.8.0 on Linux and macOS, and with 0.7.1 plus a 0.8.0 tracker test on Windows. The grey-matter session passed it on Windows.
- Final audit: go for staging. Rare leftovers are on 341.
- It replaces bb30159, which had serde_json 1.0.151 with three published advisories.
- The staged check and the publishing dry run passed on Linux from a fresh clone. They need a newer gh than 2.89; 2.105 works.
- Not tested: reservations against GitHub itself, the real download address, Linux arm64, the Kimi app.

## Note — 2026-12-25

By: claude

<!-- tkt-note:v1 61532-1798235677634875700 -->
Publishing check, 2026-12-25. Nothing was published.

- Done, on the owner's word: immutable releases are on for smileynet/tkt.
- Missing: the CARGO_REGISTRY_TOKEN repository secret. The repository has no secrets. crates.io has tkt up to 0.4.0, owned by smileynet.
- Blocker in the staged candidate 5da6c48: publish.yml checks the immutable-releases setting with github.token. GitHub's permission list requires Administration read for that endpoint, which a workflow token cannot be granted, so the run should stop before it pushes anything. This is read from the code and GitHub's list, not seen in a run. The dry run does not reach this check.
- The fix changes the candidate, so 0.6.0 needs a new draft and staging.
- Also unproven in a real run: release-github.mjs needs permissions.push from the repository endpoint with the same token.

## Note — 2026-12-26

By: claude

<!-- tkt-note:v1 76400-1798249198003506000 -->
Publishing rehearsal on GitHub, 2026-12-26 UTC. Nothing was published. 5da6c48 and cb7a07e are retired; the new candidate is f03588161b116fce6d332f931a9269ae5b01a6c8.

Found and fixed, each seen on GitHub:
- A job token gets HTTP 403 for the immutable-releases setting. The dispatcher now reads it with the owner's sign-in.
- The repository endpoint reports push: false for job tokens. The job now proves write access with releases/generate-notes.
- The pre-publish gate failed on a fresh machine, because one test built offline (run 51876733814). It passes since 284bb5d (run 51877699892).
- Release uploads were piped without a length and refused with HTTP 400. They now come from a file.
- A missing crates.io token now stops the job before any write.

Also seen working: reading releases (run 51877867107), pushing an integration commit to temporary branches, since deleted (run 51878024292), and preparing the crate without sending it (run 51878649464).

Not tried: creating, listing and publishing a draft release, sending the crate, and pushing main, stable or the tag.

## Note — 2026-12-26

By: claude

<!-- tkt-note:v1 42392-1798250185345233000 -->
Candidate ce324c97cc24c38863ffd18020fb61d11ee67728, 2026-12-26 UTC. It replaces f03588161b116fce6d332f931a9269ae5b01a6c8. Nothing was published.

- Windows 594 passed, macOS and Linux 588 passed each, none failed. Clippy, tooling checks and all four plugin packages pass.
- GitHub build run 51879820682 passed. Installers and upgrades from 0.4.0 pass on Windows, macOS and Linux with its files.
- Independent audit: go for staging, no blockers.
- feat and grey-matter checks on the new files are pending.
- After staging: run publish.yml once on GitHub without execute.

## Note — 2026-12-26

By: claude

<!-- tkt-note:v1 30316-1798250367898186400 -->
tkt 0.6.0 staged, 2026-12-26 UTC. Nothing was published.

- Candidate ce324c97cc24c38863ffd18020fb61d11ee67728, branch codex/release-tkt-0.6.0-8da4e593, build run 51879820682.
- Staging: smileynet/grey-matter branch codex/stage-tkt-060-20261225-2, review commit 41e2cde6cbc254c52803d11164dc1554b1096eb4, folder docs/agents/releases/20261225. It replaces codex/stage-tkt-060-20261225 (candidate 5da6c48).
- From fresh copies on Linux, the staged reader and the dispatcher plan passed.
- Trial run of publish.yml without execute passed on GitHub: run 51880733832.
- feat session: pass (0.8.0 on Linux and macOS; 0.7.1 plus the 0.8.0 tracker test on Windows). grey-matter session: pass with 431198f, Windows only.

Before publishing: the owner adds CARGO_REGISTRY_TOKEN and gives a separate go-ahead. A practice release in a private repository is proposed, not approved. Not tried: creating, filling and publishing a real release, sending the crate, pushing main, stable and the tag.

## Note — 2026-12-26

By: claude

<!-- tkt-note:v1 40924-1798271014320323100 -->
Practice release, 2026-12-26 UTC, approved by the owner. Nothing was published for tkt.

Private repository smileynet/tkt-release-practice, run 51916644237, using ce324c97cc24c38863ffd18020fb61d11ee67728's publishing code with the job token. Only crates.io was faked, and files were random bytes.

- Clean release: main, branch, tag, draft, 23 files, publish, immutable and stable all worked. 193 requests, 105 seconds.
- Interrupted at the 9th upload, then resumed at once: it continued the same draft.
- Failed crate send: a plain retry was refused; --retry-unconfirmed finished it. No duplicate draft or second send.
- No list lag and no failed request in 449 requests.

Not covered: sending the real crate, the real token, and the integration gate (covered separately by run 51877699892 on an earlier commit).

## Resolution (2026-12-26)

tkt 0.6.0 was published on 2026-12-26 with the owner's approval, on GitHub and crates.io, and stable moved to it. 0.5.0 was dropped. Publishing was rehearsed first in a private repository, since deleted, which led to fixes for stale lists, failed reads and refused uploads. Not tested: many people reserving numbers at once through GitHub itself, the Linux arm64 build, and the plugin inside the Kimi app.

### Verification
1. ✓ Verify concurrency and installation, then stage and publish after the predecessor and all gates pass. — "Concurrency, with local bare repositories: 24 clones created 48 tickets at once with 48 distinct numbers; reservations were not load-tested against GitHub itself. Candidate ce324c9: Windows 594 passed, macOS and Linux 588 each, 0 failed; audit go. Publishing run 51948590510 passed: v0.6.0 is immutable, all 23 staged files match the published bytes, and the crates.io checksum matches. The real installers gave tkt 0.6.0 (ce324c9) on Windows, macOS and Linux."

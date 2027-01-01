---
id: "356"
title: "Release tkt 0.7.1 on Forgejo and GitHub"
status: in_progress
blocked_by: []
validation_criteria:
  - "Product and native checks pass for the exact candidate on Windows, macOS and Linux, with any accepted gap recorded"
  - "The Kimi validator passes on the candidate's Kimi archive"
  - "v0.7.1 is published on GitHub, crates.io and Forgejo after the owner's explicit approval"
tags: ["stream:tooling"]
assignee: "claude"
---
The owner approved the preparation and deferred every other open ticket until after this release (2027-01-01). Publishing still needs a separate yes. GitHub is on 0.6.0, so public users also get the 0.6.1 and 0.7.0 changes.

## Note — 2027-01-01

By: claude

<!-- tkt-note:v1 50160-1798830877327916600 -->
2027-01-01: candidate a556fccdbc5936947bc948aa38bc3ccf8b7ac702 (branch codex/release-tkt-0.7.1-2d41ee6a, local only). Files and logs: D:/code/tkt-release-0.7.1-01.
Product and native checks (Codex, Claude, Antigravity, Kimi, Qwen) pass on Windows, macOS and Linux. The Kimi archive passed validate_plugin.py, SHA-256 ee15f108afdefdb196ac218ad163c67527ae70a2d36928485117fbb829a366f8, on all three.
First runs that failed and why: Linux had no dist on PATH; the validator was copied without plugin_common.py; Qwen 0.28.4 and 1.0.0-preview.2 as in grey-matter #321.
Still to do, and each needs the owner's approval because it puts the source on GitHub: hosted five-target build, installer and 0.6.0 to 0.7.1 binary upgrade checks, staging, publication.

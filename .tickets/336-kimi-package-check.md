---
id: "336"
title: "Check the tkt Kimi package with its validator"
status: backlog
blocked_by: []
validation_criteria:
  - "The Kimi validator passes on the released tkt Kimi archive, with its version recorded."
tags: ["stream:tooling"]
---
Owner decision, 2026-12-25: defer the Kimi harness until after 0.6.0.

The 0.6.0 Kimi archive is built and its checksum matches, but its package check has not run. It needs validate_plugin.py from Kimi's plugin-builder, passed as --kimi to tools/release-native.mjs. That file was not found on the Windows PC.

Related: 269 (update behavior), 270 (installation beyond macOS), 313 (0.6.0 release).

## Note — 2026-12-25

By: claude

<!-- tkt-note:v1 70036-1798233847291167400 -->
Correction, 2026-12-25: the validator is on this Windows PC. It passed on the bb30159 Kimi archive (validate_plugin.py, SHA-256 ee15f108afdefdb196ac218ad163c67527ae70a2d36928485117fbb829a366f8). The released archive still needs this check.

## Note — 2026-12-25

By: claude

<!-- tkt-note:v1 67028-1798234272816497800 -->
The 5da6c48 Kimi archive also passed validate_plugin.py, 2026-12-25.

---
id: "316"
title: "Verify machine policy across tkt deployment and native release checks"
status: done
blocked_by: []
spec: "docs/agents/harness-alignment.md"
validation_criteria:
  - "Before any real probes demonstrate zero Antigravity calls and install writes for work, unknown, conflicting, unbound and copied personal profiles. Simulate a permitted host and retain individual tool denials."
  - "Cover direct, forced, default and wrapper deployment and native release validation including alternate binary and disposable HOME. Unrelated targets work. Skipped required native evidence stays blocking."
  - "Match both upstream hashes and vendor receipts. Verify rollback retains the prohibition. If upstream is unavailable, record the missing prerequisite and leave this ticket open."
tags: ["stream:config", "triage:ready-for-agent", "kind:enhancement"]
assignee: "codex"
---
## What to build

Start with synthetic-home and fake-executable tests. Consume the canonical deployment and release changes from smileynet/grey-matter#312 when available. Keep both vendor receipts current. Preserve independent installation. See the [reviewed alignment plan](../docs/agents/harness-alignment.md) for the originating audit, boundaries and verification protocol.

## Acceptance criteria

- [x] Before any real probes demonstrate zero Antigravity calls and install writes for work, unknown, conflicting, unbound and copied personal profiles. Simulate a permitted host and retain individual tool denials.
- [x] Cover direct, forced, default and wrapper deployment and native release validation including alternate binary and disposable HOME. Unrelated targets work. Skipped required native evidence stays blocking.
- [x] Match both upstream hashes and vendor receipts. Verify rollback retains the prohibition. If upstream is unavailable, record the missing prerequisite and leave this ticket open.

## Resolution (2026-12-18)

Synced machine-aware deploy and native release checks from grey-matter c0f8b6e, preserving independent installation.

### Verification
1. ✓ Before any real probes demonstrate zero Antigravity calls and install writes for work, unknown, conflicting, unbound and copied personal profiles. Simulate a permitted host and retain individual tool denials. — "node tools/check-tools.mjs with fresh release fixture binary passed 75 tests, one unrelated legacy link skip. Synthetic policy denials made no Antigravity calls or installation writes."
2. ✓ Cover direct, forced, default and wrapper deployment and native release validation including alternate binary and disposable HOME. Unrelated targets work. Skipped required native evidence stays blocking. — "Default, direct, forced and alternate native binary tests passed. Git Bash deploy-skills.sh agy install --force refused an unknown synthetic home before creating .gemini. Other installations remained usable."
3. ✓ Match both upstream hashes and vendor receipts. Verify rollback retains the prohibition. If upstream is unavailable, record the missing prerequisite and leave this ticket open. — "Both sync-release-tools checks passed for 1 deployer and 22 shared files. Work override blocked a previously permitted fixture without a second invocation."

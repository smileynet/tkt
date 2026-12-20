---
id: "321"
title: "Compare standalone and combined tkt workflows on current harnesses"
status: done
blocked_by: ["316", "317", "318", "319", "320"]
spec: "docs/agents/harness-alignment.md"
validation_criteria:
  - "Pin one integrated revision and expected package per surface. Compare active bytes, hooks and observed skill selection in fresh sessions. Establish standalone behavior first and report any unavailable combined rename separately."
  - "Report Codex desktop and CLI, Claude Fable and Opus, and permitted Antigravity App and CLI separately. Only per-turn host-reported actual model IDs across writers and reviewers support model conclusions. No paid trial without scope and budget."
  - "Require no duplicate writes or foreign dependencies. Publish evidence and gaps per surface, preserve portable defaults when inconclusive and verify combined checks and rollback before adoption. No release or reserve activation."
tags: ["stream:quality", "triage:ready-for-agent", "kind:enhancement"]
assignee: "codex"
---
## What to build

Run bounded comparisons after the four workflow changes. Verify clean install, upgrade and rollback on supported targets. Preserve candidate release evidence and separate compatibility gaps from release authorization. See the [reviewed alignment plan](../docs/agents/harness-alignment.md) for the originating audit, boundaries and verification protocol.

## Acceptance criteria

- [x] Pin one integrated revision and expected package per surface. Compare active bytes, hooks and observed skill selection in fresh sessions. Establish standalone behavior first and report any unavailable combined rename separately.
- [x] Report Codex desktop and CLI, Claude Fable and Opus, and permitted Antigravity App and CLI separately. Only per-turn host-reported actual model IDs across writers and reviewers support model conclusions. No paid trial without scope and budget.
- [x] Require no duplicate writes or foreign dependencies. Publish evidence and gaps per surface, preserve portable defaults when inconclusive and verify combined checks and rollback before adoption. No release or reserve activation.

## Resolution (2026-12-20)

Published eba414d and 14 smoke receipts. Qualified isolated Claude reads and previews only. Keep defaults. No release, reserve activation or live cache changes. Recycled disposable fixtures.

### Verification
1. ✓ Pin one integrated revision and expected package per surface. Compare active bytes, hooks and observed skill selection in fresh sessions. Establish standalone behavior first and report any unavailable combined rename separately. — "9dbf107 with grey-matter 334261b. Clean install, upgrade, rollback and re-upgrade matched four bodies. Both Claude models selected tkt-orient and tkt-core with four and 55 entries. Listed Claude cache differed in 15/22 files."
2. ✓ Report Codex desktop and CLI, Claude Fable and Opus, and permitted Antigravity App and CLI separately. Only per-turn host-reported actual model IDs across writers and reviewers support model conclusions. No paid trial without scope and budget. — "Separate model and surface findings in docs/evidence/tkt-321.md. Codex read approval failed. Desktop catalog only. Antigravity explicitly excluded. Subscription accounting confirmed and no workers launched."
3. ✓ Require no duplicate writes or foreign dependencies. Publish evidence and gaps per surface, preserve portable defaults when inconclusive and verify combined checks and rollback before adoption. No release or reserve activation. — "node --test --test-concurrency=1 tools/claude-hooks.test.mjs tools/workflow-fixtures.test.mjs passed 27/27 after concurrent assertion failure. No duplicate writes. Preview misreports disabled push, confirmed and filed #325. Live writes and native upgrade remain unqualified."

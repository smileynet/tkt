---
id: "317"
title: "Unify ticket creation and interrupted publication across CLI generations"
status: done
blocked_by: ["315"]
spec: "docs/agents/harness-alignment.md"
validation_criteria:
  - "On 0.4.0 and mixed writers verify one designated creator or stop on ambiguity. Missing CLI means no manual numbered fallback. Never propose unsupported commands or rely on preview IDs."
  - "With a second clone inspect remote outcomes after pre-push and post-commit interruptions. Check reservation interruption and receipt reuse only on supporting versions. Cover new, batch and import without duplicate publication."
  - "Verify requested creation reports actual IDs, blockers and publication outcome for review. Preview-only requests never publish. Preserve tag context, templates and evidence fields."
tags: ["stream:guidance", "triage:ready-for-agent", "kind:enhancement"]
assignee: "codex"
---
## What to build

Make core the canonical allocation guide. Align work, reconcile and related examples with the installed capabilities and actual writer rollout. Preserve newly requested ticket creation followed by review. See the [reviewed alignment plan](../docs/agents/harness-alignment.md) for the originating audit, boundaries and verification protocol.

## Acceptance criteria

- [x] On 0.4.0 and mixed writers verify one designated creator or stop on ambiguity. Missing CLI means no manual numbered fallback. Never propose unsupported commands or rely on preview IDs.
- [x] With a second clone inspect remote outcomes after pre-push and post-commit interruptions. Check reservation interruption and receipt reuse only on supporting versions. Cover new, batch and import without duplicate publication.
- [x] Verify requested creation reports actual IDs, blockers and publication outcome for review. Preview-only requests never publish. Preserve tag context, templates and evidence fields.

## Resolution (2026-12-19)

Delivered shared creation and publication guidance at 3fb3d65. Offline import uses a simulated provider. No candidate release or installed CLI change.

### Verification
1. ✓ On 0.4.0 and mixed writers verify one designated creator or stop on ambiguity. Missing CLI means no manual numbered fallback. Never propose unsupported commands or rely on preview IDs. — "node --test tools/workflow-fixtures.test.mjs with PATH af88223 passed 10, skipped unsupported reservation. Mixed and missing CLI rules checked in distributed text."
2. ✓ With a second clone inspect remote outcomes after pre-push and post-commit interruptions. Check reservation interruption and receipt reuse only on supporting versions. Cover new, batch and import without duplicate publication. — "5cf6005 optimized passed 11 including reservation interruption and reuse. Observer verified unique new, batch and import commits after refused push and discarded acknowledgement."
3. ✓ Verify requested creation reports actual IDs, blockers and publication outcome for review. Preview-only requests never publish. Preserve tag context, templates and evidence fields. — "Dry-run tree unchanged. Verified tags, criteria and dependencies. Core requests review of actual IDs and publication after creation. node tools/check-tools.mjs passed 71, skipped Windows relative link."

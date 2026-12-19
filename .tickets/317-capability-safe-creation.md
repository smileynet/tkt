---
id: "317"
title: "Unify ticket creation and interrupted publication across CLI generations"
status: in_progress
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

- [ ] On 0.4.0 and mixed writers verify one designated creator or stop on ambiguity. Missing CLI means no manual numbered fallback. Never propose unsupported commands or rely on preview IDs.
- [ ] With a second clone inspect remote outcomes after pre-push and post-commit interruptions. Check reservation interruption and receipt reuse only on supporting versions. Cover new, batch and import without duplicate publication.
- [ ] Verify requested creation reports actual IDs, blockers and publication outcome for review. Preview-only requests never publish. Preserve tag context, templates and evidence fields.
---
id: "320"
title: "Make startup ticket summaries honest about scope and identity"
status: done
blocked_by: ["315"]
spec: "docs/agents/harness-alignment.md"
validation_criteria: 
  - "On 0.4.0 and main show known visible WIP and a genuinely empty scope. With WIP hidden by tags, emit an explicit incomplete-scope notice instead of None or silence. Include restricted work and absent identity."
  - "For ambiguous multi-root input prove correct attribution or explicitly skip. Test missing CLI, timeout and nonzero status without publishing diagnostics as ticket data. Never echo arbitrary stderr."
  - "Verify host-specific output contracts and zero ticket writes. Keep configured executable precedence and optional hook policy. No implicit claim, model identity inference or GUI-only step in CLI."
tags: ["stream:workflow", "triage:ready-for-agent", "kind:bug"]
assignee: "codex"
---
## What to build

Use recorded Claude and Antigravity payload shapes with isolated Node handlers and fixture CLIs only. No Antigravity executable, plugin deployment or live session in this ticket. Report live behavior as unverified until the protected integrated pilot. Preserve invocation identity and filter scope. See the [reviewed alignment plan](../docs/agents/harness-alignment.md) for the originating audit, boundaries and verification protocol.

## Acceptance criteria

- [x] On 0.4.0 and main show known visible WIP and a genuinely empty scope. With WIP hidden by tags, emit an explicit incomplete-scope notice instead of None or silence. Include restricted work and absent identity.
- [x] For ambiguous multi-root input prove correct attribution or explicitly skip. Test missing CLI, timeout and nonzero status without publishing diagnostics as ticket data. Never echo arbitrary stderr.
- [x] Verify host-specific output contracts and zero ticket writes. Keep configured executable precedence and optional hook policy. No implicit claim, model identity inference or GUI-only step in CLI.

## Resolution (2026-12-18)

Added a shared scope-aware startup snapshot, skipped ambiguous roots and preserved host envelopes. Tested offline, live Antigravity rollout remains unverified.

### Verification
1. ✓ On 0.4.0 and main show known visible WIP and a genuinely empty scope. With WIP hidden by tags, emit an explicit incomplete-scope notice instead of None or silence. Include restricted work and absent identity. — "Real installed and optimized main CLI fixtures distinguished empty, visible and tag-filtered WIP plus restricted anonymous work without exposing stderr."
2. ✓ For ambiguous multi-root input prove correct attribution or explicitly skip. Test missing CLI, timeout and nonzero status without publishing diagnostics as ticket data. Never echo arbitrary stderr. — "node --test tools/workflow-fixtures.test.mjs tools/claude-hooks.test.mjs passed 20/20 with installed 0.4.0 including missing CLI, forced timeout, failed query and multi-root checks."
3. ✓ Verify host-specific output contracts and zero ticket writes. Keep configured executable precedence and optional hook policy. No implicit claim, model identity inference or GUI-only step in CLI. — "node tools/check-tools.mjs with main binary passed 68 tests, one unrelated link skip. Both handlers preserved disposable tree hashes. Codex remained hook-free."

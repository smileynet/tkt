---
id: "320"
title: "Make startup ticket summaries honest about scope and identity"
status: in_progress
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

- [ ] On 0.4.0 and main show known visible WIP and a genuinely empty scope. With WIP hidden by tags, emit an explicit incomplete-scope notice instead of None or silence. Include restricted work and absent identity.
- [ ] For ambiguous multi-root input prove correct attribution or explicitly skip. Test missing CLI, timeout and nonzero status without publishing diagnostics as ticket data. Never echo arbitrary stderr.
- [ ] Verify host-specific output contracts and zero ticket writes. Keep configured executable precedence and optional hook policy. No implicit claim, model identity inference or GUI-only step in CLI.
---
id: "318"
title: "Recheck the selected frontier before claim and preserve ownership across handoffs"
status: open
blocked_by: ["315"]
spec: "docs/agents/harness-alignment.md"
validation_criteria:
  - "Reproduce a blocked direct claim preview on a disposable fixture. The workflow checks context, identity, ownership, dependencies, container and machine requirements before mutation even for named tickets."
  - "A planner-to-executor return or resume keeps one existing claim. Changed owner, failed push or lost race requires inspecting local and remote state. No automatic force, second claim or unrelated pickup."
  - "On a shared fixture verify owner and state from a second clone across pre-push and post-commit interruptions. A local-only claim is unpublished and never establishes shared ownership. Include authorized, restricted and orientation-only cases."
tags: ["stream:workflow", "triage:ready-for-agent", "kind:enhancement"]
---
## What to build

Align orient, work, core and roles. Treat readiness as a fresh observation. Never infer write authority from a model change, hook, reviewer or isolated checkout. See the [reviewed alignment plan](../docs/agents/harness-alignment.md) for the originating audit, boundaries and verification protocol.

## Acceptance criteria

- [ ] Reproduce a blocked direct claim preview on a disposable fixture. The workflow checks context, identity, ownership, dependencies, container and machine requirements before mutation even for named tickets.
- [ ] A planner-to-executor return or resume keeps one existing claim. Changed owner, failed push or lost race requires inspecting local and remote state. No automatic force, second claim or unrelated pickup.
- [ ] On a shared fixture verify owner and state from a second clone across pre-push and post-commit interruptions. A local-only claim is unpublished and never establishes shared ownership. Include authorized, restricted and orientation-only cases.
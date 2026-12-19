---
id: "318"
title: "Recheck the selected frontier before claim and preserve ownership across handoffs"
status: in_progress
blocked_by: ["315"]
spec: "docs/agents/harness-alignment.md"
validation_criteria: 
  - "Reproduce direct claim preview accepting a dependency-blocked ticket. Run the workflow against a stale selection. Refresh ready under the same context and identity, including owner, dependencies, container and machine. Prove zero actual claim calls for an ineligible named ticket."
  - "A planner-to-executor return or resume keeps one existing claim. Changed owner, failed push or lost race requires inspecting local and remote state. No automatic force, second claim or unrelated pickup."
  - "On a shared fixture use a second clone before push, after local commit and after remote acceptance with lost acknowledgement. Verify exact owner and one published claim after recovery. Local-only work never proves a shared claim."
tags: ["stream:workflow", "triage:ready-for-agent", "kind:enhancement"]
assignee: "codex"
---
## What to build

Align orient, work, core and roles. Treat readiness as a fresh observation. Never infer write authority from a model change, hook, reviewer or isolated checkout. See the [reviewed alignment plan](../docs/agents/harness-alignment.md) for the originating audit, boundaries and verification protocol.

## Acceptance criteria

- [ ] Reproduce direct claim preview accepting a dependency-blocked ticket. Run the workflow against a stale selection. Refresh ready under the same context and identity, including owner, dependencies, container and machine. Prove zero actual claim calls for an ineligible named ticket.
- [ ] A planner-to-executor return or resume keeps one existing claim. Changed owner, failed push or lost race requires inspecting local and remote state. No automatic force, second claim or unrelated pickup.
- [ ] On a shared fixture use a second clone before push, after local commit and after remote acceptance with lost acknowledgement. Verify exact owner and one published claim after recovery. Local-only work never proves a shared claim.
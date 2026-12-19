---
id: "318"
title: "Recheck the selected frontier before claim and preserve ownership across handoffs"
status: done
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

- [x] Reproduce direct claim preview accepting a dependency-blocked ticket. Run the workflow against a stale selection. Refresh ready under the same context and identity, including owner, dependencies, container and machine. Prove zero actual claim calls for an ineligible named ticket.
- [x] A planner-to-executor return or resume keeps one existing claim. Changed owner, failed push or lost race requires inspecting local and remote state. No automatic force, second claim or unrelated pickup.
- [x] On a shared fixture use a second clone before push, after local commit and after remote acceptance with lost acknowledgement. Verify exact owner and one published claim after recovery. Local-only work never proves a shared claim.

## Resolution (2026-12-19)

368505b aligns skill and role guidance with real frontier filtering. This is a workflow check, not atomic enforcement. Init excerpts follow with 319.

### Verification
1. ✓ Reproduce direct claim preview accepting a dependency-blocked ticket. Run the workflow against a stale selection. Refresh ready under the same context and identity, including owner, dependencies, container and machine. Prove zero actual claim calls for an ineligible named ticket. — "PATH af88223 and optimized 5cf6005 passed node --test --test-name-pattern=stale tools/workflow-fixtures.test.mjs. Blocked preview accepted. Zero actual claims for dependency, missing machine capability, ownership, eligibility, context and parent failures."
2. ✓ A planner-to-executor return or resume keeps one existing claim. Changed owner, failed push or lost race requires inspecting local and remote state. No automatic force, second claim or unrelated pickup. — "Simulated handback resumed published WIP. Another identity stopped. Empty effective capability set bypasses native filtering, now explicitly checked in workflow."
3. ✓ On a shared fixture use a second clone before push, after local commit and after remote acceptance with lost acknowledgement. Verify exact owner and one published claim after recovery. Local-only work never proves a shared claim. — "Observer saw original branch through local commit and push rejection, then exactly one claim for worker after retry with acknowledgement ignored. node tools/check-tools.mjs passed 72, skipped Windows relative link."

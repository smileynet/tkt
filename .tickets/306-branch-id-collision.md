---
id: "306"
title: "Tracked branches can push duplicate ticket numbers already on main"
status: in_progress
blocked_by: []
priority: high
validation_criteria:
  - "Run independent clone tests covering tracked branches, retries, previews and no-push."
tags: ["stream:workflow", "kind:bug", "triage:ready-for-agent"]
---
## Source

Owner request 2026-12-12. See [reproduction and alternatives](../docs/agents/ticket-number-allocation.md) and ADR 0006. Follow-up outside 0.5.0. The reservation design needs a separate decision.

## Reproduction

With f48e54b on an isolated bare remote, seed 01, push branches feature/b and feature/c with tracking, then create a ticket on main followed by one on each branch. All three creations report pushed ID 02. Both feature clones see 02-main-next.md on origin/main. Git merges both branches cleanly. Validation reports duplicate-id for 02.

## Acceptance criteria

- [ ] New, batch and import observe the integration branch and tracked branch on allocation and retry without changing the checkout or publication target.
- [ ] Test default branch names, narrow fetches, forks, no-push, dry runs, failure diagnostics and untracked branches.
- [ ] Document that observation cannot reserve IDs across concurrent writers. Retain duplicate validation and historical repair.
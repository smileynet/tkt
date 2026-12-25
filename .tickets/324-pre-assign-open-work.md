---
id: "324"
title: "Pre-assign open tickets to an agent without claiming them"
status: done
blocked_by: []
validation_criteria:
  - "A disposable repo shows an open ticket assigned to agent A is hidden from B in ready, claimable by A without --force, and refused for reassignment without --force"
  - "cargo test passes"
tags: ["stream:workflow", "kind:enhancement"]
assignee: "claude"
---
## Intent Source
Observed in a consumer repo (2026-12): a primary agent filed 26 review tickets for one worker session and was asked to "assign them to this harness and session" while leaving them `open`. tkt records `assignee` only through `claim`, which also moves the ticket to `in_progress`. The agent had to write `assignee:` into each file's frontmatter by hand, bypassing tkt's commit and plan sync.

## Context
- #194 added `assignee`, claim-by-assignment and frontier ownership. Its evidence records that `new`/`edit --assignee` were deliberately absent.
- `--agents` restricts who may claim; it does not record an owner, so `ready` still treats the work as unowned.
- Handoff (`claim --force`) changes ownership but also requires an in-progress transition.

## Behavioral Outcome
A primary can pre-assign open work to a named worker without starting it. `ready` shows it to that worker only, and the worker's `claim` succeeds without `--force`.

## Acceptance Criteria
- [ ] `tkt new`/`batch`/`edit` accept an assignee (or a dedicated `assign ID AGENT` / `unassign ID` command), validated with the same slug rules as `--agent`, and leave status unchanged.
- [ ] Assigning work already owned by another agent is refused without `--force`, matching claim's ownership check.
- [ ] `ready` hides pre-assigned open work from other identities and reports it as hidden, as for restricted work.
- [ ] `query -o json` and `capabilities -o json` expose the new field or command.
- [ ] Docs and the roles reference describe pre-assignment versus claim.

## Resolution (2026-12-25)

tkt assign ID... --to AGENT and tkt unassign ID... set or clear the owner of open or backlog tickets in one commit, leaving status alone. ready, claim and query already honoured assignee. Roles reference and contract describe assignment versus claim. Done in e0a5357.

### Verification
1. ✓ A disposable repo shows an open ticket assigned to agent A is hidden from B in ready, claimable by A without --force, and refused for reassignment without --force — "e0a5357: assigning_reserves_open_work_until_its_agent_claims_it covers hidden from B, claimable by A without --force, and refused reassignment without --force."
2. ✓ cargo test passes — "Full gate on this tree: 569 Rust tests passed, 0 failed, 1 ignored (subprocess entry point); tooling passed."

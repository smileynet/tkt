---
id: "311"
title: "Keep offline drafts outside numbered ticket storage"
status: done
blocked_by: ["310"]
validation_criteria:
  - "Demonstrate no remote writes or numbered tickets in draft and preview modes."
tags: ["stream:tooling", "kind:enhancement"]
---
## Source
Owner-approved ticket allocation waves, December 12, 2026. See tkt #306 and the ticket-number-allocation proposal.

## Acceptance criteria
- [x] Demonstrate no remote writes or numbered tickets in draft and preview modes.

## Resolution (2026-12-12)

done: Create unnumbered worktree drafts with collision protection

### Verification
1. ✓ Demonstrate no remote writes or numbered tickets in draft and preview modes. — "reservation_offline passed for draft, duplicate draft, dry-run and no-push. Remote refs and worktree stayed unchanged."

---
id: "341"
title: "Fix the small findings from the 0.6.0 audit"
status: backlog
blocked_by: []
validation_criteria:
  - "Each finding below is fixed with a test, or closed with a reason."
tags: ["stream:tooling"]
---
None of these held up 0.6.0.

1. With commit hooks set to run, a hook that refuses the commit leaves the ticket and plan half changed.
2. The advice after a lost push does not mention tkt rebase.
3. Git autostash can unstage work that was staged.
4. `tkt new --blocked-by 1` stores 1 as typed instead of 01, so validate reports a dangling blocker and the ticket stays blocked. 0.4.0 does the same.
5. npm audit reports advisories for the tar package used by the release tooling. The tkt program does not contain it.

Source: 0.6.0 audit and grey-matter compatibility check, 2026-12-25. Related: 313.
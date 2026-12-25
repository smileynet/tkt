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

## Note — 2026-12-25

By: claude

<!-- tkt-note:v1 72384-1798234269194191200 -->
More from the final 0.6.0 audit, 2026-12-25. None blocked staging.

6. If another program blocks even reading the allocation lock file, tkt leaves the file behind without a warning. The next tkt new is refused, and its error names the file to delete.
7. The warning about a ticket file left after a lost push does not say to delete it. Left there, it causes a duplicate-id error.
8. tkt open cuts a link at joining characters (U+200C, U+200D), as in some Persian or emoji links. Percent-encoded links are not affected.
9. The tar update is a major version and the release tools are shared, so do it together with grey-matter ticket 322.

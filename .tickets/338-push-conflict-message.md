---
id: "338"
title: "Name the right commit when a push conflict stops a rebase"
status: backlog
blocked_by: []
priority: low
validation_criteria:
  - "After a rebase conflict, the message names the user's own commit and gives steps that finish or undo the rebase."
tags: ["stream:tooling", "kind:bug"]
---
Found by the 0.6.0 audit, 2026-12-25. Two clones edited one title. The second tkt edit said the upstream commit was created locally, left the repository mid-rebase and advised git push. local_commit_push_error in src/git.rs reads HEAD after the rebase has moved it. 0.4.0 also stops mid-rebase but names no commit. Not a 0.6.0 blocker.
---
id: "333"
title: "Say which branch a ticket change landed on"
status: done
blocked_by: []
priority: medium
validation_criteria:
  - "A note from a worktree on another branch names that branch and says it is not on the default one."
  - "A note on the default branch prints nothing new."
tags: ["stream:workflow", "kind:enhancement"]
assignee: "claude"
---
`tkt note` writes to the branch that is checked out. From a worktree, a session's notes landed on its own branch, and the others never saw them. The session had to build a separate notes branch.

Must do:

- After `note`, `claim`, `close` or `edit` on a branch other than the default one, print the branch and that others will not see the change until it is merged. Put it in the JSON too.
- Say it once for each command, on stderr. It never blocks.

Writing straight to the default branch from a worktree is a larger idea. Leave it out here.

From an audit of one game project on 2026-12-25: nine sessions' reports, and tries in a throwaway repository. The owner asked for these tickets the same day and has not chosen between designs.

## Resolution (2026-12-25)

Changes to existing tickets print one line naming the branch when the commit is not on the default branch, and add branch{name, default} to JSON. The default comes from the cached remote HEAD, or the only main/master in a local repository; when unknown it stays quiet. Done in 4e74bfd.

### Verification
1. ✓ A note from a worktree on another branch names that branch and says it is not on the default one. — "4e74bfd: tests/off_branch.rs runs note, claim, edit and close from a worktree branch and finds one warning naming side and trunk each time."
2. ✓ A note on the default branch prints nothing new. — "4e74bfd: tests/off_branch.rs finds no warning on the default branch, or on a branch that publishes to it. Full gate on this tree: 571 Rust tests passed, 0 failed, 1 ignored (subprocess entry point); tooling passed."

---
id: "323"
title: "Clear the reservation upstream predicate lint on pinned Rust"
status: in_progress
blocked_by: []
validation_criteria:
  - "Check missing, allocation and unrelated upstream behavior."
  - "Run cargo clippy --all-targets -- -D warnings and reservation regressions."
tags: ["stream:quality", "kind:bug"]
assignee: "claude"
---
## What to build

During #319, mise run check reached Clippy on Rust 1.95.0 and failed on the unchanged upstream reservation predicate introduced by 3bbda911. Simplify the expression without changing how the allocation branch is excluded. Preserve the missing upstream case. Windows debug startup is tracked separately in #322.

## Acceptance criteria

- [ ] Verify equivalent behavior for absent, matching and other upstreams.
- [ ] Run the pinned all-target lint and reservation checks.
---
id: "323"
title: "Clear the reservation upstream predicate lint on pinned Rust"
status: done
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

- [x] Verify equivalent behavior for absent, matching and other upstreams.
- [x] Run the pinned all-target lint and reservation checks.

## Resolution (2026-12-25)

Already fixed in 1ae929d: the predicate now reads is_none_or(reference != ledger), which is the exact negation of the old form. Verified on 27eb7bd; no new change.

### Verification
1. ✓ Check missing, allocation and unrelated upstream behavior. — "is_none_or(|u| u.reference != L) equals !is_some_and(|u| u.reference == L) for absent, ledger and other upstreams. reservation_offline, _range, _replay and _concurrent_clones pass."
2. ✓ Run cargo clippy --all-targets -- -D warnings and reservation regressions. — "cargo clippy --locked --all-targets -- -D warnings is clean on rustc 1.95.0 at 27eb7bd, and all five reservation regressions pass."

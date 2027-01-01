---
id: "351"
title: "Qwen release archive carries the conditional ticket rule"
status: done
blocked_by: []
priority: medium
validation_criteria:
  - "The vendored deployer matches grey-matter"
  - "An archive built from a tkt commit contains rules/tickets.md and passes the native Qwen check"
  - "The repository checks pass"
tags: ["stream:tooling", "kind:bug"]
assignee: "claude"
---
GitHub installs of the Qwen extension load rules/tickets.md, but the release archive lacks it (found in ticket 350). grey-matter ticket 328 adds metadata.deploy.qwenRules to the shared deployer. Sync it and declare the rule.

## Resolution (2027-01-01)

258f5fe syncs deploy.mjs 1.16.0 and declares qwenRules. The hooks in the same archive do not run when Qwen is started from cmd or PowerShell on Windows; that is filed separately.

### Verification
1. ✓ The vendored deployer matches grey-matter — "sync-release-tools.mjs --deployer --write passed; beec9f6 first corrected a stale recorded hash (the file was byte-identical to grey-matter c94bb78)"
2. ✓ An archive built from a tkt commit contains rules/tickets.md and passes the native Qwen check — "Built at 258f5fe: tkt-0.7.0-qwen.tar.gz holds rules/tickets.md; validateQwenPackage passed on Qwen Code 0.32.0, 56 files matched, four skills listed and offered. In a live stub session the rule reached the model after a .tickets file was read"
3. ✓ The repository checks pass — "Windows at 258f5fe: check-tools 88 passed, 7 skipped, 0 failed; fmt and clippy clean; cargo test 228 + 369 passed, 1 ignored"

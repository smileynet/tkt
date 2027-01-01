---
id: "350"
title: "Releases also build and check a Qwen Code archive"
status: done
blocked_by: []
priority: medium
validation_criteria:
  - "grey-matter's sync-release-tools check reports no findings for this repository"
  - "A local build from a tkt commit emits tkt-<version>-qwen.tar.gz with the four skills, the session-start hook files and QWEN.md"
  - "The native Qwen check passes on that archive"
  - "Release docs list the Qwen archive and its check option"
  - "The repository checks pass"
tags: ["stream:tooling", "kind:enhancement"]
assignee: "claude"
---
grey-matter ticket 327 added a qwen host to the shared release tools, so tkt's vendored copies are out of date. Sync them, and update release docs and any check that assumes four plugin archives. Each release gains one asset. Publication stays out of scope.

## Resolution (2027-01-01)

ee7375f syncs the shared release tools from grey-matter 21cf1b7 and updates the release docs. No tkt test or CI script assumed four plugin archives. The archive omits rules/tickets.md, because the shared Qwen builder does not copy rules. Nothing was published.

### Verification
1. ✓ grey-matter's sync-release-tools check reports no findings for this repository — "node scripts/sync-release-tools.mjs --target D:/code/tkt in grey-matter: status pass, 22 files, no findings"
2. ✓ A local build from a tkt commit emits tkt-<version>-qwen.tar.gz with the four skills, the session-start hook files and QWEN.md — "release-artifacts.mjs build and verify at ee7375f: 5 assets, 4 skills. tkt-0.7.0-qwen.tar.gz (sha256 030870c5...) holds tkt-core, tkt-orient, tkt-work, tkt-reconcile, claude-hooks.json, session-start.mjs, ticket-context.mjs and QWEN.md"
3. ✓ The native Qwen check passes on that archive — "Windows, Qwen Code 0.32.0 cli.js, disposable home, loopback stub: validateQwenPackage passed; 55 installed files matched and exactly the four tkt: skills were listed and offered to the model"
4. ✓ Release docs list the Qwen archive and its check option — "docs/releasing.md names the five archives including the Qwen one, and explains --qwen with the Windows cli.js path"
5. ✓ The repository checks pass — "Windows: check-tools.mjs 88 passed, 7 skipped, 0 failed; cargo fmt --check and clippy -D warnings clean; cargo test 228 + 369 passed, 1 ignored"

---
id: "350"
title: "Releases also build and check a Qwen Code archive"
status: in_progress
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
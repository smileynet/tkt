---
id: "351"
title: "Qwen release archive carries the conditional ticket rule"
status: in_progress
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
---
id: "337"
title: "Say when reopening a ticket leaves it assigned"
status: in_progress
blocked_by: []
priority: low
validation_criteria:
  - "Setting a claimed ticket back to open names the remaining assignee and how to clear it."
tags: ["stream:tooling", "kind:enhancement"]
assignee: "claude"
---
Reported by the grey-matter session on 2026-12-25 and reproduced with 0.6.0 (93c79fa).

`tkt edit 1 --status open` on a ticket claimed by x keeps assignee x and says nothing. `tkt ready --agent y` then reports 1 hidden ticket and does not list it.

Not a regression from the installed 0.4.0 (9cefd0e). Keeping the assignee may be right, because `tkt assign` reserves open work on purpose. Suggested change: a hint at edit time that points to `tkt unassign`.
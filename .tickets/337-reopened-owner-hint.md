---
id: "337"
title: "Say when reopening a ticket leaves it assigned"
status: done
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

## Resolution (2026-12-25)

Setting a claimed ticket back to open or backlog now names the remaining assignee and suggests tkt unassign, in text and as a still-assigned hint in JSON. The assignee is kept, because assigning open work is deliberate. -q and TKT_ADVICE=0 silence it. Fixed alongside: tkt init -q no longer prints the agent block.

### Verification
1. ✓ Setting a claimed ticket back to open names the remaining assignee and how to clear it. — "tests/assignee.rs reopening_a_claimed_ticket_names_the_owner_it_keeps passes; full suite 581 passed, 0 failed, 1 ignored on Windows, 2026-12-25."

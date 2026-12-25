---
id: "331"
title: "Support a plan that lists only the next few tickets"
status: in_progress
blocked_by: []
priority: medium
validation_criteria:
  - "In a partial plan, --check passes with open tickets that have no row, and fails on a row with an unknown id."
  - "In a partial plan, --fix updates a changed status and adds no row."
  - "A project without the setting behaves as before."
tags: ["stream:workflow", "kind:enhancement"]
assignee: "claude"
---
One project keeps `docs/plan.md` as a hand-ordered list of the next ten. `sync-plan --check` then reports `missing-plan-row` for every other open ticket, and `--fix` appended 210 rows.

Must do:

- A project setting for a partial plan. `--check` then judges only the rows that are there: status and unknown ids.
- `--fix` updates those rows and appends none.
- Without the setting, `--fix` says how many rows it will append before it writes when there are more than a few.

Related: 169, 184 (narrative plans), 187 (projection from all tickets).

From an audit of one game project on 2026-12-25: nine sessions' reports, and tries in a throwaway repository. The owner asked for these tickets the same day and has not chosen between designs.
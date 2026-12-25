---
id: "331"
title: "Support a plan that lists only the next few tickets"
status: done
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

## Resolution (2026-12-25)

plan.partial = true makes sync-plan check and repair only the rows present and add none. Without it nothing changes, except --fix says how many rows it is adding when more than three. Done in dc75734.

### Verification
1. ✓ In a partial plan, --check passes with open tickets that have no row, and fails on a row with an unknown id. — "dc75734: a_partial_plan_is_judged_only_on_the_rows_it_has passes --check with five unlisted open tickets and fails on unknown id 99."
2. ✓ In a partial plan, --fix updates a changed status and adds no row. — "dc75734: the same test updates a stale status and finds no added row."
3. ✓ A project without the setting behaves as before. — "dc75734: a_whole_plan_says_how_many_rows_it_will_add still reports five missing rows and appends them. Full gate on this tree: 580 Rust tests passed, 0 failed, 1 ignored (subprocess entry point); tooling passed."

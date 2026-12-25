---
id: "332"
title: "Let a project require a name on notes and claims"
status: done
blocked_by: []
priority: medium
validation_criteria:
  - "With the setting on, note and claim without a name write nothing and say how to give one."
  - "With the setting off, both work as today and print the hint."
tags: ["stream:workflow", "kind:enhancement"]
assignee: "claude"
---
160 of 502 notes in one project say `By: anonymous`, because those sessions had not set `TKT_AGENT`. With several sessions on one board, nobody can ask the author.

Must do:

- A project setting that refuses `note` and `claim` without an identity. The message says to use `--agent NAME` or set `TKT_AGENT`.
- Off by default. Then an anonymous note prints one line saying how to set a name.

From an audit of one game project on 2026-12-25: nine sessions' reports, and tries in a throwaway repository. The owner asked for these tickets the same day and has not chosen between designs.

## Resolution (2026-12-25)

identity.required = true refuses note and claim without --agent or TKT_AGENT. It is off by default; an unnamed note or claim then works and prints how to add a name. Done in ad272a7.

### Verification
1. ✓ With the setting on, note and claim without a name write nothing and say how to give one. — "ad272a7: a_project_can_require_a_name_on_notes_and_claims finds HEAD and the work tree unchanged and both ways to give a name in the error."
2. ✓ With the setting off, both work as today and print the hint. — "ad272a7: the same test with the setting off succeeds and finds the hint. Full gate on this tree: 572 Rust tests passed, 0 failed, 1 ignored (subprocess entry point); tooling passed."

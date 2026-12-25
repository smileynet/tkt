---
id: "332"
title: "Let a project require a name on notes and claims"
status: in_progress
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
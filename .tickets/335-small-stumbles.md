---
id: "335"
title: "Smooth three small command-line stumbles"
status: in_progress
blocked_by: []
priority: low
validation_criteria:
  - "cancel reports every missing detail in one message."
  - "A number without its leading zeros finds the ticket when only one matches, and is refused when two do."
  - "One note command can go to several tickets in one commit, and writes to none if any id is wrong."
tags: ["stream:workflow", "kind:enhancement"]
assignee: "claude"
---
Seen in one session, 2026-12-25:

- Cancelling a duplicate took three tries, because `--reason`, `--note` and `--by` were each reported missing on their own. 170 fixed the same thing for `close`.
- `tkt claim 1` says there is no ticket "1" when the ticket is `01`.
- The same note on twelve tickets needed twelve commands and made twelve commits.

From an audit of one game project on 2026-12-25: nine sessions' reports, and tries in a throwaway repository. The owner asked for these tickets the same day and has not chosen between designs.
---
id: "335"
title: "Smooth three small command-line stumbles"
status: done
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

## Resolution (2026-12-25)

One shared lookup accepts a number without leading zeros and refuses two fits; commits and files keep the full ID. note takes several IDs in one commit. cancel lists every missing option at once. Done in 8fdc857.

### Verification
1. ✓ cancel reports every missing detail in one message. — "8fdc857: cancel_names_everything_missing_at_once."
2. ✓ A number without its leading zeros finds the ticket when only one matches, and is refused when two do. — "8fdc857: a_number_without_leading_zeros_finds_its_only_ticket and a_number_that_fits_two_tickets_is_refused."
3. ✓ One note command can go to several tickets in one commit, and writes to none if any id is wrong. — "8fdc857: one_note_reaches_several_tickets_in_one_commit_or_none. Full gate on this tree: 576 Rust tests passed, 0 failed, 1 ignored (subprocess entry point); tooling passed."

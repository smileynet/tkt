---
id: "330"
title: "Show similar tickets before filing a new one"
status: done
blocked_by: []
priority: high
validation_criteria:
  - "Filing 'Make a new worker dig and unload slower than you do' names an existing 'Make a new worker dig and unload slower than the player'."
  - "An unrelated title prints nothing."
  - "Exit code and stdout are the same as today, and TKT_ADVICE=0 silences it."
tags: ["stream:workflow", "kind:enhancement"]
assignee: "claude"
---
One session filed 653 and 658 with nearly the same title 15 minutes apart. Another ticket, 651, repeated 588. A written rule to search first did not stop it.

Must do:

- `tkt new` and `batch` print up to five open or recently closed tickets with similar titles, on stderr and as `hints[]` in JSON.
- Closed ones count: a repeat of finished work means it came back.
- It never blocks and never asks. `TKT_ADVICE=0` turns it off, as for the batch nudge (171).

A working stand-in is `ops/find.py` in the we-built-this-city repository. It scores shared words, title words three times.

From an audit of one game project on 2026-12-25: nine sessions' reports, and tries in a throwaway repository. The owner asked for these tickets the same day and has not chosen between designs.

## Note — 2026-12-25

By: claude

<!-- tkt-note:v1 55452-1798216637374844000 -->
Scope as built: titles only, rarer words weighing more, at least two shared words and half of the weighted words. On we-built-this-city this would have spoken up on 36 of 651 filings. It finds 653/658 but not 588/651, which share no title words, so repeats told in other words still need a search. Closed tickets count at any age, not only recent ones.

## Resolution (2026-12-25)

new and batch name up to five tickets with similar titles, in any status, on stderr and in JSON hints[]. It never blocks. Repeats told in other words are not found. Done in db0205d.

### Verification
1. ✓ Filing 'Make a new worker dig and unload slower than you do' names an existing 'Make a new worker dig and unload slower than the player'. — "db0205d: a_repeated_title_names_the_earlier_ticket_even_when_closed uses these two titles."
2. ✓ An unrelated title prints nothing. — "db0205d: unrelated_titles_and_silenced_advice_print_nothing."
3. ✓ Exit code and stdout are the same as today, and TKT_ADVICE=0 silences it. — "db0205d: the tests check success, unchanged human stdout and TKT_ADVICE=0. JSON stdout gains hints[] as the ticket asks. Full gate on this tree: 578 Rust tests passed, 0 failed, 1 ignored (subprocess entry point); tooling passed."

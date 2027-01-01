---
id: "355"
title: "Store --blocked-by IDs as the ticket's real ID"
status: done
blocked_by: []
validation_criteria:
  - "tkt new, batch and edit with --blocked-by 1 store 01, and the ticket unblocks when 01 closes"
assignee: "claude"
---
Item 4 of #341.

## Resolution (2027-01-01)

Blockers resolve to the ticket's own ID; an ID with no ticket stays as typed for validate to report.

### Verification
1. ✓ tkt new, batch and edit with --blocked-by 1 store 01, and the ticket unblocks when 01 closes — "short_ids::blockers_are_stored_as_the_tickets_own_id covers new, batch, edit and unblocking; cargo test: 598 passed, 0 failed, 1 ignored"

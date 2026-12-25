---
id: "334"
title: "Release claims that nobody is working on"
status: done
blocked_by: []
priority: medium
validation_criteria:
  - "The preview lists only claims older than the given time and changes nothing."
  - "Releasing returns the ticket to open, clears the assignee and records the previous owner."
  - "A claim newer than the limit is untouched."
tags: ["stream:workflow", "kind:enhancement"]
assignee: "claude"
---
Five tickets stayed claimed for 9 to 30 hours with nobody on them. `tkt audit` can show old work in progress, but each one had to be reopened by hand.

Must do:

- One command that lists claims older than a given time with owner, age and last note, and releases them only when told to.
- Released tickets go back to `open`, lose their assignee and get a note saying who held them.
- It never runs by itself: a long quiet job can still be alive.

Related: 324, which assigns without claiming.

From an audit of one game project on 2026-12-25: nine sessions' reports, and tries in a throwaway repository. The owner asked for these tickets the same day and has not chosen between designs.

## Resolution (2026-12-25)

tkt unclaim --older-than AGE lists claims by time since the last claim or note, with owner and last note. Only --apply releases them: open, no assignee, and a note naming who held it. Nothing runs by itself. Done in e0a5357.

### Verification
1. ✓ The preview lists only claims older than the given time and changes nothing. — "e0a5357: unclaim_releases_only_old_claims_and_only_when_told checks the preview lists only old claims and leaves HEAD unchanged."
2. ✓ Releasing returns the ticket to open, clears the assignee and records the previous owner. — "e0a5357: the same test checks status open, no assignee, and the previous owner in the note and plan rows after --apply."
3. ✓ A claim newer than the limit is untouched. — "e0a5357: the same test leaves a new claim and a recently noted old claim in progress. Full gate on this tree: 569 Rust tests passed, 0 failed, 1 ignored (subprocess entry point); tooling passed."

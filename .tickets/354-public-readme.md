---
id: "354"
title: "Make the README's main install path work for public readers"
status: done
blocked_by: []
validation_criteria:
  - "A reader without the private network can install tkt from the README's first instructions"
assignee: "claude"
---
The README leads with Tailscale-only Depot and Forgejo links. Lead with GitHub and crates.io, and remove the private address.

## Resolution (2027-01-01)

README leads with GitHub and crates.io. The address remains in git history, which the owner accepted.

### Verification
1. ✓ A reader without the private network can install tkt from the README's first instructions — "The Install section starts with the GitHub installers; grep finds no private address in README, docs, skills, src or tools"

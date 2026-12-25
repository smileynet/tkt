---
id: "327"
title: "Write a short tkt block into AGENTS.md and keep the manual elsewhere"
status: done
blocked_by: []
validation_criteria:
  - "A fresh tkt init adds under 1,500 characters to AGENTS.md, and the full manual is reachable from it."
  - "Running init --write again in a repository with a relocated manual leaves AGENTS.md short."
  - "Upgrading a repository with the long block keeps all text outside the markers."
assignee: "claude"
---
In one repository the block `tkt init` writes takes 16,070 of the 20,088 characters in AGENTS.md. Every agent loads all of it at the start of every session, including agents that never touch a ticket.

The owner, 2026-12-24: "File a ticket with tkt to reduce this verbosity in the deployed template".

Must do:

- Write a short block by default: what tkt is, the few rules an agent breaks without it (claim first, close with evidence, never edit status by hand), and a pointer to the full manual.
- Put the full manual somewhere loaded only when needed: a separate file, the tkt skill or `tkt` itself. Keep one copy.
- `tkt init --write` in a repository that already moved the manual updates it there and does not put the long block back into AGENTS.md. Today `tkt init --agent-only --write docs/agents/tkt-reference.md` can write the manual elsewhere, but nothing remembers that choice.
- Update the long block already deployed in existing repositories, keeping any text outside the markers.

Related: 226 restructured this repository's own AGENTS.md. This is about the block other projects receive.

## Resolution (2026-12-25)

init installs a block under 1,500 characters; the only full copy of the rules is tkt manual. init --write finds a manual the project moved to another file, refreshes it there and shortens the old long block, keeping text outside the markers. Done in 64efa36.

### Verification
1. ✓ A fresh tkt init adds under 1,500 characters to AGENTS.md, and the full manual is reachable from it. — "64efa36: tests/onboarding.rs asserts the installed block is under 1,500 characters and points to tkt manual; tests/parent_cli.rs checks the pointer for all six targets."
2. ✓ Running init --write again in a repository with a relocated manual leaves AGENTS.md short. — "64efa36: onboarding test reruns init --write with a relocated manual; AGENTS.md stays short and the manual is refreshed where it was moved."
3. ✓ Upgrading a repository with the long block keeps all text outside the markers. — "64efa36: onboarding test upgrades a repository holding the long block and compares the text outside the markers. Full gate: 564 Rust tests passed, 1 ignored subprocess entry point, tooling passed."

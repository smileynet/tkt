---
id: "329"
title: "Make a close without proof easy to see afterwards"
status: done
blocked_by: []
priority: high
validation_criteria:
  - "A close on warn without evidence names the unproven criteria in the ticket file."
  - "--force past a failed gate is refused without a reason, and the reason is in the Resolution."
  - "audit lists both kinds, and lists nothing for a fully proven close."
tags: ["stream:workflow", "kind:enhancement"]
assignee: "claude"
---
With evidence on `warn`, `tkt close --check-all` ticks every box, prints one warning and records nothing about it. In one project three tickets closed with the owner's notes or their own finish line unmet, and nobody noticed from the ticket.

Must do:

- The ticket's Resolution says which validation criteria closed without evidence.
- `--force` past a failed gate needs a reason, and the Resolution keeps it.
- `tkt audit` lists both.
- When `close` prints its warning, it also lists the criteria by number and text.

ADR 0001 (warn by default, block by choice) is the owner's decision, so this does not change the default. Refusing by default would need that ADR amended first. Related: 92, 124, 170, 179.

From an audit of one game project on 2026-12-25: nine sessions' reports, and tries in a throwaway repository. The owner asked for these tickets the same day and has not chosen between designs.

## Resolution (2026-12-25)

Unproven criteria are marked ✗ with 'no evidence' in the Resolution. --force past an unmet gate needs --resolution, and the gates it passed are recorded. audit reports unproven-criteria and forced-closure. Done in 128c3af.

### Verification
1. ✓ A close on warn without evidence names the unproven criteria in the ticket file. — "128c3af: tests/close_proof.rs closes under the warn policy without evidence and reads the unproven criterion back from the ticket file."
2. ✓ --force past a failed gate is refused without a reason, and the reason is in the Resolution. — "128c3af: tests/close_proof.rs is refused without a reason, then finds the reason and the passed gate in the Resolution."
3. ✓ audit lists both kinds, and lists nothing for a fully proven close. — "128c3af: tests/close_proof.rs checks audit reports both kinds and nothing for a proven close. Full gate on this tree: 567 Rust tests passed, 0 failed, 1 ignored (subprocess entry point); tooling passed."

---
id: "322"
title: "Restore Windows debug startup for version and capability checks"
status: in_progress
blocked_by: []
validation_criteria:
  - "Reproduce or bound the Windows debug startup failure under ordinary stack settings."
  - "Verify fresh debug and optimized version, help and capability output and compare command schemas."
  - "Add regression coverage and run the full project gate with evidence."
tags: ["stream:quality", "kind:bug", "triage:ready-for-agent"]
assignee: "claude"
---
## What to build

Restore ordinary debug CLI startup without changing the public command surface. During #315 on Windows, cargo build --locked --offline succeeded at 5cf6005. The debug executable overflowed its stack on both --version and capabilities. A repeated --version exited -1073741571. The optimized build reported 0.4.0 (5cf6005). See [baseline](../docs/evidence/workflow-baseline-315.md) and [previous investigation](../docs/evidence/note-83.md). Localize the failing frame before changing code.

## Acceptance criteria

- [ ] Reproduce or bound the Windows debug startup failure under ordinary stack settings.
- [ ] Verify fresh debug and optimized version, help and capability output and compare command schemas.
- [ ] Add regression coverage and run the full project gate with evidence.
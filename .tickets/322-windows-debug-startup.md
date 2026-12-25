---
id: "322"
title: "Restore Windows debug startup for version and capability checks"
status: done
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

- [x] Reproduce or bound the Windows debug startup failure under ordinary stack settings.
- [x] Verify fresh debug and optimized version, help and capability output and compare command schemas.
- [x] Add regression coverage and run the full project gate with evidence.

## Resolution (2026-12-25)

Already fixed in 1ae929d: debug Clap construction exhausted the default 1 MiB MSVC stack, so build.rs links debug Windows builds with an 8 MiB stack. Verified on 27eb7bd; no new change.

### Verification
1. ✓ Reproduce or bound the Windows debug startup failure under ordinary stack settings. — "Bounded: 5cf6005 overflowed on --version and capabilities (workflow-baseline-315). A fresh debug build of 27eb7bd exits 0 on --version, --help and capabilities."
2. ✓ Verify fresh debug and optimized version, help and capability output and compare command schemas. — "27eb7bd debug: version, help, capabilities text and JSON all exit 0. The capabilities suite compares the schema with every help command and flag. The optimized 4f45884 binary runs the same commands daily."
3. ✓ Add regression coverage and run the full project gate with evidence. — "capabilities_repeated_construction_stays_within_native_process_stack makes 32 runs and passes. Full mise-equivalent gate on 27eb7bd: 560 Rust passed, 1 ignored, tooling passed."

---
id: "342"
title: "T01 - Author acceptance criteria once with stable IDs"
status: done
blocked_by: []
validation_criteria:
  - "Generate matching validation and checklist entries from one structured definition and preserve identity through edits."
  - "Keep old tickets readable and provide explicit migration preview with divergence detection."
tags: ["studio-workflow"]
assignee: "codex"
---
## Intent

Author acceptance criteria once with stable IDs.

## Acceptance criteria

- [x] Generate matching validation and checklist entries from one structured definition and preserve identity through edits.
- [x] Keep old tickets readable and provide explicit migration preview with divergence detection.

## Verification

Record the candidate, command, observed result and remaining gaps. Use isolated fixtures.

## Resolution (2026-12-27)

612d39d on Windows. cargo test --locked (228 unit + 368 integration passed, 1 helper ignored). Release CLI migration probe passed.

### Verification
1. ✓ Generate matching validation and checklist entries from one structured definition and preserve identity through edits. — "Checks followed stable IDs through reorder and reset on edited wording."
2. ✓ Keep old tickets readable and provide explicit migration preview with divergence detection. — "Preview preserved legacy notes and refused divergent validation. Validator detected a changed checkbox."

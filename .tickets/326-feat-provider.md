---
id: "326"
title: "R4 Bind the trusted provider and preserve required closure"
status: done
blocked_by: []
validation_criteria:
  - "the eight old/new tracker × provider × policy combinations are classified with explicit expected results. Force the intended paths in each fixture. Both supported pairs work on their own policy. Unsupported combinations must hold required closure. Test the oldest deployed gate-aware tracker. Inventory and retire pre-gate writers since no local CLI can constrain arbitrary programs. No-policy repos run without Feat or provider probes. Missing, staged-deleted or malformed required policies cannot enable bypass."
tags: ["feat-rename"]
---
Depends on R2 and R3. Update `src/features.rs`, capability advertisement, tests and operator guidance. Provide a read-only JSON resolver for the same path used by the bridge. Prefer exactly one local, no-includes, absolute `tkt.featPath`, then an installed sibling `feat-cli` only when no override exists. Detect legacy or conflicting overrides and give migration instructions. Reject invalid explicit values, checkout paths after canonicalization and unowned binaries before invocation. Validate capabilities through the trusted path before use.

- Keep `enabled` based on policy presence in HEAD or worktree. Preserve informational guidance on new, claim and reopen. Require close validation before writes, including force and dry-run. Check identity, protocol, event, ticket, unchanged HEAD, expected outcome, receipt, target and timeout/size limits. Test malformed or mismatched replies with trusted fixtures.
- **Accept when** the eight old/new tracker × provider × policy combinations are classified with explicit expected results. Force the intended paths in each fixture. Both supported pairs work on their own policy. Unsupported combinations must hold required closure. Test the oldest deployed gate-aware tracker. Inventory and retire pre-gate writers since no local CLI can constrain arbitrary programs. No-policy repos run without Feat or provider probes. Missing, staged-deleted or malformed required policies cannot enable bypass.

## Resolution (2026-12-21)

Added the verified Feat resolver and required provider validation in 4f45884.

### Verification
1. ✓ the eight old/new tracker × provider × policy combinations are classified with explicit expected results. Force the intended paths in each fixture. Both supported pairs work on their own policy. Unsupported combinations must hold required closure. Test the oldest deployed gate-aware tracker. Inventory and retire pre-gate writers since no local CLI can constrain arbitrary programs. No-policy repos run without Feat or provider probes. Missing, staged-deleted or malformed required policies cannot enable bypass. — "mise run check passed. tests/cutover.py passed 8 version combinations, staged deletion, foreign binaries and rollback on Windows and Ubuntu WSL. tests/paired.py passed real forced and dry-run denials, proof and successful close."

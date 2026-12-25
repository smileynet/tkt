---
id: "90"
title: "tkt open <id>: find URLs in ticket body and open in browser"
status: done
blocked_by: []
priority: low
validation_criteria:
  - "`tkt open <id>` opens first URL found in ticket body"
tags: ["cli", "kind:enhancement", "triage:ready-for-agent", "stream:workflow", "gate:evidence"]
assignee: "claude"
---

# tkt open: find URLs in ticket body and open in browser

## Current executable contract — 2026-11-03

Select the first HTTP(S) URL in body order; never launch other schemes. Provide a no-launch listing/preview path and obey global dry-run. Do not prompt interactively for multiple URLs in the first version. Verify exact portable launcher arguments with isolated substitutes, missing IDs and no-URL behavior. Actual OS browser launch remains outside available verification; no workaround of the browser restriction.

This contract supersedes conflicting historical proposals below.

## Context

dstask's `open` command finds URLs in task notes and opens them in the browser. Tickets often reference PRs, docs, or design links — `tkt open <id>` saves the manual copy-paste.

## What to build

```bash
tkt open 03
# → Opening: https://github.com/smileynet/tkt/pull/42

tkt open 03 --list
# → URLs in ticket 03:
# →   1. https://github.com/smileynet/tkt/pull/42
# →   2. https://docs.example.com/deploy-guide
```

Behavior:
- Scans ticket body (below frontmatter) for URLs
- Opens the first URL found (or prompts if multiple with `--list`)
- Uses `xdg-open` (Linux), `open` (macOS), `start` (Windows)
- Error if no URLs found in ticket

## Acceptance criteria

- [x] `tkt open <id>` opens first URL found in ticket body
- [x] `tkt open <id> --list` shows all URLs numbered
- [x] Cross-platform: xdg-open / open / start
- [x] Error message if no URLs in ticket
- [x] Error message if ticket not found


## Triage — 2026-11-02

Disposition: `kind:enhancement`, `triage:ready-for-agent`; stream `cli`.

Deferred URL helper is absent from src/cli.rs. --list must list without launching; launch only the explicit selected/default URL and handle Windows without shell interpolation.

This assessment supersedes conflicting historical planning notes above. Evidence, remaining unknowns and board coverage: [full-board triage](../docs/agents/ticket-triage-2026-11-02.md). Historical `.scratch` references are optional provenance, not required implementation inputs; use the durable inline contract and current tracked sources.


## Reactivation — 2026-11-03

The owner requested review of all parked work and execution of actionable tickets. This supersedes earlier blanket deferral. See [the parked-work review](../docs/parked-review-2026-11-03.md) for current scope and sequencing. Independent critic review is required before closure.

## Note — 2026-11-04

By: codex

<!-- tkt-note:v1 85356-1793774519777637300 -->
Execution limitation: automatic approval review rejected the command that would write the URL-launcher implementation with the reason blocked by policy. The command was rejected before execution; no source file was created and no browser was launched. No alternate route will be used to bypass the rejection. Acceptance remains pending; keep this ticket in progress with gate:evidence while other actionable work continues.

## Note — 2026-11-04

By: codex

<!-- tkt-note:v1 83808-1793774537759824500 -->
## Planning gate

Automatic approval review rejected writing the URL-launcher implementation as blocked by policy. No source was created or browser launched. Execution acceptance remains pending until the environment permits the implementation; continue other actionable tickets without a bypass or dashboard feedback ask.

## Note — 2026-11-04

By: anonymous

<!-- tkt-note:v1 106800-1793793410745834700 -->
2026-11-04 review: prior automatic approval review rejection of writing launcher implementation remains blocked by policy. No changed approval state establishes an allowed implementation path; no retry, alternate route or browser launch attempted. Ticket remains gated. See docs/evidence/remaining-six-review-2026-11-04.md.

## Note — 2026-11-08

By: anonymous

<!-- tkt-note:v1 119-1794172692673860000 -->
2026-11-08 audit: no implementation exists and no active codex work is underway. Return to open with the existing evidence gate and low priority; prior policy-rejection notes remain historical, not proof of current ineligibility.

## Note — 2026-12-12

By: anonymous

<!-- tkt-note:v1 38940-1797092270520351000 -->
Deferred from 0.5.0. Independent URL-opening enhancement. Retain the HTTP(S), no-launch preview and dry-run contract.

## Resolution (2026-12-25)

tkt open ID opens the first http or https link in the ticket body and --list prints them all, numbered. Windows uses rundll32 instead of start, because start would run whatever follows an ampersand in a link. The owner added this to 0.6.0 on 2026-12-25.

### Verification
1. ✓ `tkt open <id>` opens first URL found in ticket body — "tests/open.rs and the src/commands/open.rs unit tests pass on Windows within 592 passed, 0 failed. They cover link order, listing, dry run, a missing ticket and a ticket without links. The installed tkt open 90 exited 0 on Windows; nobody confirmed the browser tab. macOS and Linux use a stand-in launcher in tests."

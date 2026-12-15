# tkt workflow alignment

Audit of [e24da1b](https://github.com/smileynet/tkt/tree/e24da1b52716a92b1bb1141dfa6b758a047768de), 2026-12-15. [Delivery queue](../plan.md) · [Companion plan in grey-matter](https://github.com/smileynet/grey-matter/blob/7c6f6fd/docs/agents/proposals/26-shared-skill-intent.md).

## Decision

Keep the four public skill names and the tkt plugin identity. Keep tkt useful by itself. The companion project owns delivery coordination, model selection guidance and its own rename. tkt owns the CLI contract, accurate guidance, ticket state and observable effects. A model handback inside one conversation creates no new claim. Use distinct invocation identities when ownership must be distinguishable. Anonymous unrestricted use remains supported. Neither a ticket tag nor an agent slug determines whether Antigravity may run.

Do not introduce a model router, CLI changes or a second set of skill bodies. Maintain one contract with small entry-point reminders and native packaging tests. Distributed guidance must work without the companion plugin. Keep model-specific experiments in maintainer fixtures. Check unconfirmed reports from every source, including anonymous reports. Work currently singles out Codex for explicit disposition. Follow the [surface checklist](agent-guidance-surfaces.md) and [standalone packaging rules](plugin-maintenance.md).

## Evidence at review time

| Observation | Consequence |
|---|---|
| [Core](../../skills/tkt-core/SKILL.md) checks capabilities, while [Work](../../skills/tkt-work/SKILL.md) still describes true-max scanning and manual allocation. The installed 0.4.0 CLI (af88223) listed neither allocation nor draft. | If no writer is designated, resolve ownership before creating. Never allocate numbered tickets by hand. Use one designated writer until the [allocation rollout](ticket-number-allocation.md) is actually ready. |
| Before new audit tickets, `tkt --agent codex ready` showed no frontier. With #301 blocked by #300, `tkt claim 301 --dry-run --no-push` said “Would claim 301”. No mutation occurred. [Roles](../../skills/tkt-core/references/roles.md) documents the difference. | Check eligibility in the intended context immediately before claim. Distinguish a lost race from interrupted publication. |
| [Orient](../../skills/tkt-orient/SKILL.md) recommends a cleanup close. Core suggests forced close for superseded work. Here a close preview without evidence was refused and force is disabled. | Follow [ADR 0004](../adr/0004-cancelled-status.md). Report historical warnings, retire superseded work honestly and require real evidence before marking completion. Checkbox counts and validation-criterion counts are independent. |
| The [Claude hook](../../.claude-plugin/hooks/session-start.mjs) and [Antigravity hook](../../.claude-plugin/hooks/agy-session-start.mjs) forward successful command stdout. With a temporary unmatched tag on the 0.4.0 CLI, query warned that one in-progress ticket was filtered. Both startup handlers returned “None.” for in-progress work while an all-context read still showed #300. Antigravity uses the first matching workspace. | Test incomplete context and multiple roots. A startup snapshot cannot authorize a write. |
| Codex and Antigravity 0.4.0 installations each differed from one of 21 tracked skill files, the newer core guidance. Claude reported an enabled 0.4.0 cache with seven changed and six missing files, including roles and native-hooks references. | Compare against the intended package, account for host-specific omissions and verify the active source in a fresh session. These are working-tree comparisons, not proof that a release artifact was faulty. |
| The deployer and native release verifier each matched their canonical grey-matter counterpart by SHA-256. [Deployment](../../tools/deploy.mjs) and [native validation](../../tools/release-native.mjs) can both invoke Antigravity. | Consume both upstream changes via the two vendor receipts. A local fork or checking only the default install would miss a path. |

## Sequencing and boundaries

First freeze a standalone offline test matrix. In parallel, prepare a tkt-side simulated host test for [smileynet/grey-matter#312](https://github.com/smileynet/grey-matter/blob/7c6f6fd/.tickets/312-antigravity-host-policy.md). That external prerequisite is unrelated to local #312. Verify the upstream policy implementation before importing it. Never place a foreign ID in local blocked_by. Keep all pre-policy work offline from Antigravity on prohibited computers. Preserve the host classification across temporary test homes and reject unknown, copied or unbound classifications. A skipped required native check cannot grant release clearance.

Exercise the create, claim, evidence and hook cases independently. Stage each in isolated fixtures. Require the protected deployment path before installing changed packs. Run the final compatibility comparison after integration. Use [project workflow](../../AGENTS.md) for publication and [deployment maintenance](plugin-maintenance.md) for ownership. If a rollout fails, restore only owned content to the last policy-protected package and verify in a new session. Do not replace another session's cache.

**Release scope.** Keep #300–302's 0.5.0 candidate f48e54b and paired grey-matter 1d57a116 separate from main, and preserve #313's allocation rollout checks. Neither new work nor a pilot result changes their pins, authorizes shipment, defers open work or substitutes for outstanding native receipts. Changes proposed for any release require explicit scope reconciliation and fresh evidence. No dependency on the companion skill rename for standalone work.

## Qualification

Use disposable repositories with controlled remotes and telemetry disabled. Verify publication from a second clone after interruptions. Require claim evidence before acting on shared work and tie verification to the tested revision. Test reservations only where supported. Pin CLI capabilities, package bytes, plugin source, effective instructions, hooks, identity, tag context and machine requirements. Test tkt alone first. Repeat selected cases alongside the companion pack when available. Qualify the combined rename only after the companion migration. Require one active tkt workflow per intent, no duplicate mutation and no foreign skill dependency.

- [Codex](https://developers.openai.com/codex/skills/) can expose names without descriptions. Check both desktop and PATH CLI. Ask what is next, request creation, select work and request a read-only reconciliation. Observe the actual route and mutations. Include an explicit preview.
- [Antigravity](https://antigravity.google/docs/models/#orchestrator) hands control between planner and executor. On permitted personal machines, check local App and CLI independently. A handback retains the ticket, caller and publication state. Keep IDE and standalone model evidence separate.
- In [Claude Code](https://code.claude.com/docs/en/skills), compare Fable and Opus separately. Test startup context, concurrent reviewers, pending verification and progress updates. A review or update alone never closes work.

For proposed behavior changes use the companion protocol per skill, host and requested model. Pin the common revision and vary one instruction only. Isolate profiles and worktrees or serialize and verify state restoration. Predeclare a held-out target, a no-write control, a pending-work control and session, time and usage caps. AB then BA on each case takes 12 fresh sessions. No authorized budget means no paid trials. Require the same baseline failure twice, both adapted passes and all controls passing. Reject any unauthorized mutation, duplicate ticket, invented evidence or premature completion. Mixed outcomes, drift and missing receipts are inconclusive. Pin speed and effort settings. Require host-reported writer and reviewer identities for model-specific conclusions. Missing or mismatched identities permit only surface observations. Retain defaults where evidence is insufficient. Record actual commands, matched outputs, Git state, requested versus evidenced models and gaps. Keep raw sensitive data out of reports.

## Adversarial review record

The review separates observations from proposed fixes. It used independent repository, workflow and release reviewers, Claude Fable 5.2 and the Antigravity CLI requested with Carbon Medium. Claude reported the model name. Antigravity returned review text without an independently verifiable served-model field. These critiques did not test a planner/executor transition.

| Review | Finding and resolution |
|---|---|
| First pass | Both external critics challenged the allocation fallback. Confirmed in Work. The local review found the direct-claim gap and reporter-specific verification. The installation audit established two separately vendored entry points. |
| Counterexamples | A filtered board looked empty even with active work. The installed CLI denied a close preview without required evidence. Its dry-run claim accepted a blocked ticket. Preserve these as regression scenarios using disposable repos. |
| Reassessment | Fable requested explicit mismatch handling and remote checks after interrupted publication. Use a second clone. Legacy writers can operate serially with a designated creator. Refuse when coordination cannot be established. |
| Rejected inferences | Truncated excerpts did not prove a corrupted core file. The full file distinguishes validation criteria from checkboxes. Hooks already inherit environment variables, so avoid hardcoding an agent, changing executable precedence or copying arbitrary stderr. Missing Codex sidecars in a Claude package alone do not establish a Claude defect. |

### Reproduce the startup observation

On the audited revision, set a process-only tag filter matching no tickets, leave the stored context untouched and compare the in-progress query with its all-context form. The filtered command succeeded with a diagnostic on stderr. Pass UTF-8 JSON without a byte-order mark to each SessionStart handler with this repository as the only root. Both summaries omitted the filter. The issue is loss of scope, not the fact that filtering worked.

The source package passed static validation. The 14 selected Node tests covering syntax, hooks and deploy validation passed. Those tests do not establish real-world skill selection. No candidate artifacts, release tickets or live installed skills were changed by the audit.

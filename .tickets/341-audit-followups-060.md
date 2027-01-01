---
id: "341"
title: "Fix the small findings from the 0.6.0 audit"
status: backlog
blocked_by: []
validation_criteria:
  - "Each finding below is fixed with a test, or closed with a reason."
tags: ["stream:tooling"]
---
None of these held up 0.6.0.

1. With commit hooks set to run, a hook that refuses the commit leaves the ticket and plan half changed.
2. The advice after a lost push does not mention tkt rebase.
3. Git autostash can unstage work that was staged.
4. `tkt new --blocked-by 1` stores 1 as typed instead of 01, so validate reports a dangling blocker and the ticket stays blocked. 0.4.0 does the same.
5. npm audit reports advisories for the tar package used by the release tooling. The tkt program does not contain it.

Source: 0.6.0 audit and grey-matter compatibility check, 2026-12-25. Related: 313.

## Note — 2026-12-25

By: claude

<!-- tkt-note:v1 72384-1798234269194191200 -->
More from the final 0.6.0 audit, 2026-12-25. None blocked staging.

6. If another program blocks even reading the allocation lock file, tkt leaves the file behind without a warning. The next tkt new is refused, and its error names the file to delete.
7. The warning about a ticket file left after a lost push does not say to delete it. Left there, it causes a duplicate-id error.
8. tkt open cuts a link at joining characters (U+200C, U+200D), as in some Persian or emoji links. Percent-encoded links are not affected.
9. The tar update is a major version and the release tools are shared, so do it together with grey-matter ticket 322.

## Note — 2026-12-26

By: claude

<!-- tkt-note:v1 36992-1798249211154130000 -->
After 0.6.0: sync the shared upload fix from grey-matter 7125510b5864add0a7620fdf35f1dac1028bccf9 (scripts/release-github.mjs, SHA-256 079dabec4b902c01c02986653a55672435a55edf8039d6072af572050e71d825, as reported by the grey-matter session; verify when syncing). Update tools/release-vendor.json and remove tkt's own upload() from ciReleaseApi in tools/publish-reviewed.mjs. Keep its immutableEnabled and releases() overrides: a job token still cannot make those reads. Tell the grey-matter session whether the first real upload worked.

## Note — 2026-12-26

By: claude

<!-- tkt-note:v1 7516-1798249815903966000 -->
Shared publisher follow-up: the grey-matter session filed the list-lag and failed-read fixes for after its 0.3.0, based on tkt 8da4e59, and will send the commit. Sync it then and drop tkt's workarounds where the shared code covers them.

Known limit in 0.6.0: a restarted publishing run relies on GitHub's release list, so a lagging list could make it create a second draft. It then stops with 'multiple releases match the candidate tag'. Before retrying a stopped run, confirm the existing draft shows on the releases page; add that step to docs/releasing.md.

## Note — 2026-12-26

By: claude

<!-- tkt-note:v1 80968-1798289165083354900 -->
Seen while publishing 0.6.0: right after a dispatch, GitHub returned the new run before its title was filled in, so dispatch-publication.mjs failed with 'observed run differs from saved dispatch identity' although it was the right run. Observing again passed. Treat a queued run with missing details as not ready yet, and say in docs/releasing.md to observe, never redispatch, on that message.

## Note — 2027-01-01

By: claude

<!-- tkt-note:v1 37724-1798828482488036800 -->
Items 4, 5 and 9 and the two publisher notes are done in #353 and #355 for 0.7.1. The rest waits.

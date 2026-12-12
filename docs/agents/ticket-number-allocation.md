# Prevent duplicate ticket numbers across branches

Proposed December 12, 2026. Follow-up to [ADR 0006](../adr/0006-allocation-remote-observation.md). This is a design for a later release. The commands and settings proposed below are not available in 0.5.0.

## Decision requested

Keep short decimal ticket numbers. First make every allocator fetch and inspect the shared integration branch, even from a tracked feature branch. Then offer shared repositories a Git-backed reservation branch. For grey-matter and tkt I recommend enabling reservations once all writers have upgraded. Keep the user-facing command `tkt new`. Do not make people run a preliminary sync or copy an ID between commands.

Fetching closes a stale-read gap. Only a shared write can settle which writer owns the next number before the CLI returns it.

## Reproduction

I tested tkt 0.5.0 candidate `f48e54b` with three independent clones of a disposable bare Git remote. I used sequential commands, with pushes enabled. No timing race was necessary.

| Step | Observed result |
| --- | --- |
| Create a seed ticket on main and branch twice at that commit. Push both branches with tracking. | All three have 01. |
| Create a ticket on main. | 02-main-next.md pushes successfully. |
| Create one ticket on each tracked feature branch. | Both report success with 02, as 02-change-b.md and 02-change-c.md. Both clones already see 02-main-next.md in origin/main. |
| Merge both branches into main. | Git accepts the different paths. The merged tree has three tickets numbered 02. `tkt validate` fails with duplicate-id. |

[Upstream selection](../../src/git.rs) prefers the tracked branch. [GitTransaction::scan_names](../../src/transaction.rs) combines local filenames with that one upstream. The numeric allocator uses the maximum plus one. A fetch can refresh origin/main without the allocator consulting it. A local lock cannot coordinate clones, and pushing to different branches causes no competing update to the same ref. Ticket 281 fixed observation when pushes are disabled. It did not establish a shared sequence.

In a second experiment, two clones saw the same main tip and prepared distinct reservation commits for 03 against one shared branch. Git accepted the first and rejected the second. After fetching the winner, the second clone published 04. This tested Git's serialization primitive, not a finished allocator or crash recovery.

## Proposed CLI experience

On a shared project the operator configures the authority once. These example keys are proposed, not current configuration.

```toml
[allocation]
mode = "reserve"
remote = "origin"
branch = "main"
ledger = "tkt/allocations"
```

For a fork, use the canonical project remote here, often `upstream`, while continuing to publish tickets to the feature branch on the fork. Refuse reservation if the canonical project denies write access. Do not quietly switch to the fork's own counter.

If main ends at 02, the next two successful requests can look like this:

```text
$ tkt new change-b --title "Improve ticket search"
Created 03 on feature/b (reserved on origin, pushed)
$ tkt new change-c --title "Document ticket search"
Created 04 on feature/c (reserved on origin, pushed)
```

Preserve existing quiet output. In JSON, add an allocation object with mode, authority, observed revision, request ID and reservation state. Keep the existing publication outcome separate. A failed branch push must report the durable local path and reserved ID so the caller can resume without allocating another number.

## First change — observe the right branches

1. Resolve the publication target separately from the allocation source. Keep existing publication policy. Use an explicit project allocation remote and branch when configured. Otherwise use the selected remote's advertised default branch, usually main. Never guess between a fork and its parent. Report the selected refs and require configuration for ambiguous remotes.
2. Fetch the exact default and tracked refs, including on narrow clones. Read the fetched commit IDs and their ticket trees without merging, rebasing, switching branches or touching unrelated staged changes. Deduplicate identical refs. A local-only repository retains its current behavior.
3. Use the union of the local ticket directory, tracked upstream and integration branch. Preserve padding and existing numeric parsing. Include all statuses, irrespective of tag context, assignment or filters. Apply the same policy on retries, across [new](../../src/commands/new.rs), [batch](../../src/commands/batch.rs) and [GitHub import](../../src/commands/import.rs). Import currently uses a separate deferred fetch path. Preserve its input snapshot and recovery journal.
4. In ordinary mode keep ADR 0006's offline warning for push-disabled work. Explicitly mark the result unreserved. Fail before mutation if a required remote cannot be observed in publishing mode. Dry runs use cached state only and report that the final ID is unresolved.
5. Check the proposed merge tree with `tkt validate` in required CI. Check duplicate IDs and conflicting edits to the same filename. Show both owners and paths for repair. Never silently renumber an already published ticket or rewrite ambiguous prose.

With only this change, both feature branches in the example can still choose 03. Even scanning every remote branch leaves that race.

## Recommended shared mode — reserve once

Use a dedicated branch such as `refs/heads/tkt/allocations` on the single configured authority. This branch stores only allocation records. It must never be merged into the code branch. Enforce fast-forward-only updates, deny deletion, restrict writers, and exclude it from unrelated deployment workflows. The implementation must check host permissions before activation.

- **Bootstrap.** Pause allocation briefly. Inventory published ticket branches and known unmerged work, resolve existing duplicates, then seed the maximum including retired IDs where known. Require updated clients and a merge check before declaring the repository protected. A missing ledger after activation is a hard failure. Only an explicit initialization operation may create it.
- **Request.** Validate input first. Persist a random request ID, payload digest, intended target and item count in the existing recovery mechanism before sending anything. Keep ticket prose and user details off the allocation branch. The same request ID must bind to the same payload and count.
- **Reserve.** Fetch the ledger and integration refs. Propose the next number above all observed IDs and the ledger high-water mark. Commit a record containing the request ID, digest, first number and count on top of the fetched ledger tip. Push that child to the ledger with an ordinary fast-forward push. Distinct request IDs ensure two requests cannot accidentally produce the same commit. A batch or import reserves one range in input order.
- **Resolve contention.** On rejection or lost response, fetch and search for the request ID. Reuse an accepted range. If a different request advanced the tip, recompute and retry with bounded jitter. If the tip did not advance or policy denied the write, stop with an actionable error. Never force-push. An ambiguous outcome stays pending until reconciled.
- **Create and publish.** Materialize the ticket with the confirmed ID and a durable link to the reservation. Keep branch publication separate. Retry publication with the same reservation after unrelated push conflicts. If local commit or publication fails, preserve the journal, ID and recovery instructions. An abandoned reservation leaves a gap and is never recycled. Distinguish reserved, committed locally and published in JSON while retaining the existing id and path fields.
- **Offline and no-push.** Never write a reservation under `--no-push`, disabled pushes or dry-run. In strict mode return an explicit error before writing a numbered ticket if reservation is unavailable. Offer an unnumbered local draft outside the ticket directory as a later enhancement. Show the reason and recovery command. No silent downgrade to unsafe numbering.
- **Enforcement.** The merge check must verify that each new ID has a matching reservation, including range position and original ticket identity. A branch that copies another reservation must not acquire a second ticket under the same ID. Grandfather existing tickets at the agreed baseline. Protect the ledger from rewrites and untrusted contributions. A trusted service is preferable if contributors cannot write that branch.

## Alternatives

| Approach | Concurrent branches | Cost and fit |
| --- | --- | --- |
| Fetch main and tracked upstream | Reduces stale choices only | Smallest compatible fix. Ship first with honest diagnostics. |
| Fetch all remote branches | Sees published work only | More network and stale-branch noise. No protection against concurrent writers or unpushed tickets. |
| Central ticket branch for the tickets themselves | One ordered publication point | Simpler than reservations if ticket files can live apart from code. Changes local queries, plan sync, reviews and historical checkouts. |
| Shared allocation branch | Unique for cooperating writers | Recommended for existing numeric workflows. One extra remote write per request. Requires online access, permissions and tolerance for gaps. |
| Atomic push of ledger and ticket branch | Both updates succeed or both fail | Attractive optimization for one remote that supports atomic pushes. Requires rebuilding speculative commits after contention. Does not serve local-only or fork-to-parent writes. |
| Hosted sequence service or issue tracker | One authority when all writers use it | Suitable for protected repositories. Adds credentials, uptime, idempotency and provider coupling. Avoid creating empty public issues just to obtain numbers. |
| UUID or hash identity with short display aliases | Practical offline uniqueness | Best when disconnected creation is essential. Requires changes to filenames, references, sorting, dependencies, dashboards and agent output. A short prefix alone still needs ambiguity checks. |

## Implementation evidence on December 12, 2026

Implemented on [development main](https://github.com/smileynet/tkt/commit/ac4ec1bed21201ce0b48906eda5a3cbe0db2310a) for the next minor. Follow the [CLI instructions](../../README.md#ticket-numbers-across-branches) for actual commands. The design above describes the intended rollout. The current implementation uses a local worktree journal, commit trailers and ordered Git blob digests of slugs. It relies on a trusted protected origin ledger. The CLI checks the push URL and actual write result. Repository administrators still need to verify protection and permissions. Published JSON includes a request key. Recovery uses the local journal and Git history.

- 20 tracked clones independently created tickets 11 through 30 without moving main.
- A separate simultaneous run used six single creates, seven two-ticket batches and seven imports with a simulated GitHub provider. All 27 numbers from 41 through 67 were unique. Every branch matched its remote commit. Elapsed time per writer ranged from 2.10 to 10.71 seconds against a local bare repository. Hosted latency remains unmeasured.
- A real merge accepted reserved tickets 20 through 22 and rejected unreserved ticket 23. An interrupted local write reused the accepted reservation. Manual reconciliation is required for existing committed tickets.
- Before activation, verify protection, upgrade all writers, rehearse denied writes and lost acknowledgements on the hosting service and record install evidence in 313. No production ledger was initialized.

## Rollout and release tests

- Reproduce the three-clone case with tracked branches, a non-main default, a fork, a single-branch clone and an offline remote. Verify no implicit pull or branch change. Check the selected source in JSON.
- Race at least 20 independent clones across multiple branches with mixed single, batch and import requests. Require zero duplicate or overlapping confirmed IDs, stable order and no missing published references. Measure extra remote trips, latency and retry counts.
- Interrupt before and after reservation, local commit and push. Simulate a lost acknowledgement, denied writes, stale refs and exhausted retries. Recover the same ID for the same request. Verify no remote writes in previews or no-push mode.
- Test mixed old/new clients, duplicate IDs with different filenames, the same filename with different content, ledger deletion, migration and rollback. Disable new allocations before rollback and retain the high-water mark.
- Update CLI help, capabilities, JSON examples, tkt-core, tkt-work and grey-matter ticket conventions together. Teach agents to use the returned ID, never predict the next number. Keep `tkt rebase` as recovery for historical collisions.

## Research

- [Git fetch](https://git-scm.com/docs/git-fetch) supports explicit remote refs. [Git pull](https://git-scm.com/docs/git-pull) also integrates history, an unwanted side effect during ticket creation.
- [Git push](https://git-scm.com/docs/git-push) documents ordinary branch fast-forward checks and optional atomic multi-ref publication. The prototype used normal branch pushes.
- [GitHub reference API](https://docs.github.com/en/rest/git/refs) offers a hosted alternative for managing refs. A native Git transport keeps the core feature portable.
- [Beads quickstart](https://github.com/gastownhall/beads/blob/main/docs/getting-started/quickstart.md) documents hash IDs for concurrent branch work. This is prior art. The recommendation here preserves familiar numeric citations.
- [RFC 9562](https://www.rfc-editor.org/rfc/rfc9562.html) specifies UUIDs, including time-ordered UUIDv7. A request identifier can be independent of the human ticket number.

---
id: "353"
title: "Use the shared publisher waits and tar 8.2.4 in tkt's release tools"
status: done
blocked_by: []
validation_criteria:
  - "tkt's publisher uses the shared waits and read retries and keeps only the job-token differences"
  - "npm audit reports no vulnerabilities"
assignee: "claude"
---
Sync grey-matter #322, #323 and #330 (items 5, 9 and the two publisher notes of #341).

## Resolution (2027-01-01)

Synced grey-matter #322, #323 and #330 and removed tkt's own retry, draft, upload and publish workarounds.

### Verification
1. ✓ tkt's publisher uses the shared waits and read retries and keeps only the job-token differences — "tools/publish-reviewed.mjs keeps only immutableEnabled and releases overrides; check-tools --release: 94 tests, 87 pass, 0 fail, 7 skipped"
2. ✓ npm audit reports no vulnerabilities — "npm audit: found 0 vulnerabilities with tar 8.2.4"

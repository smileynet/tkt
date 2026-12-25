---
id: "340"
title: "Bring the full test run under a minute on Windows"
status: backlog
blocked_by: []
priority: low
validation_criteria:
  - "The full Windows test run finishes in under 60 seconds with no test removed."
tags: ["stream:tooling", "kind:enhancement"]
---
Owner request, 2026-12-25: speed up the tests. Sharing one test binary and prepared repositories took it from about 200 s to 131 s. What remains is program starts: a claim still runs 32 Git processes and takes about 2.4 s on this PC. Combine the remaining read-only Git calls, then split the longest tests: rollback_journal (98 s under load), rejected_push and reservation_concurrent_clones. More test threads did not help.
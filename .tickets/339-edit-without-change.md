---
id: "339"
title: "Say when an edit changes nothing"
status: backlog
blocked_by: []
priority: low
validation_criteria:
  - "Setting a field to its current value reports no change instead of a crash."
tags: ["stream:tooling", "kind:bug"]
---
Found by the 0.6.0 audit, 2026-12-25. An edit that sets a field to its current value ends with 'crash: git commit failed:' and exit code 2, without a reason. 0.4.0 does the same. Not a 0.6.0 blocker.
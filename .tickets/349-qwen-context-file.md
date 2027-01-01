---
id: "349"
title: "Qwen extension loads tkt's contributor guide into every session"
status: in_progress
blocked_by: []
priority: medium
validation_criteria:
  - "qwen extensions list shows only QWEN.md under Context files for tkt, with its four skills still listed"
  - "A test fails if qwen-extension.json stops naming an existing QWEN.md"
  - "The repository checks pass"
tags: ["stream:tooling", "kind:bug"]
assignee: "claude"
---
qwen-extension.json sets no contextFileName, so Qwen Code 0.32.0 loads the root AGENTS.md (about 11.5 KB of contributor guidance) in every project of every Qwen user. An empty value falls back to the same default. Add a short QWEN.md that maps bare skill names to tkt:<skill> and name it in the manifest.
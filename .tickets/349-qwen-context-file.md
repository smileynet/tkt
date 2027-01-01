---
id: "349"
title: "Qwen extension loads tkt's contributor guide into every session"
status: done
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

## Resolution (2027-01-01)

8cd2737 adds QWEN.md and sets contextFileName. Installs from GitHub pick it up once it is published there.

### Verification
1. ✓ qwen extensions list shows only QWEN.md under Context files for tkt, with its four skills still listed — "Qwen Code 0.32.0, disposable QWEN_HOME, linked checkout: Context files went from AGENTS.md to QWEN.md only; tkt-core, tkt-orient, tkt-reconcile and tkt-work listed"
2. ✓ A test fails if qwen-extension.json stops naming an existing QWEN.md — "tests/plugin_manifests.rs qwen_extension_names_its_own_context_file passes; it asserts the manifest value and that the file exists"
3. ✓ The repository checks pass — "Windows: check-tools.mjs exit 0 (7 opt-in or platform skips), cargo fmt --check clean, clippy -D warnings clean, cargo test 228 + 369 passed, 1 ignored"

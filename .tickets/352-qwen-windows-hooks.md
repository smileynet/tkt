---
id: "352"
title: "tkt hooks do nothing when Qwen Code is started from cmd or PowerShell on Windows"
status: in_progress
blocked_by: []
priority: high
validation_criteria:
  - "In a Qwen session started without Git Bash on Windows, a direct edit writing status: done to a ticket is refused and a harmless edit is allowed"
  - "The session-start hook runs in that session"
  - "The same hooks still work in Claude Code, ZCode and Qwen under Git Bash, including install paths with spaces"
tags: ["stream:tooling", "kind:bug"]
assignee: "claude"
---
Observed with Qwen Code 0.32.0 on Windows, tkt archive at 258f5fe, a scripted loopback model and a disposable Qwen home.

Under Git Bash (MSYSTEM set) both hooks run: writes of status: done through edit and write_file are refused, and a harmless ticket edit is allowed. Without it Qwen picks cmd.exe and passes the literal quotes in the command to node, which fails with Cannot find module '..."C:\...\pre-tool-use.mjs"'. Qwen treats the failure as a warning, so the edit to status: done goes through and no ticket summary appears at session start.

The command is node "${CLAUDE_PLUGIN_ROOT}/..." in .claude-plugin/claude-hooks.json, shared by Claude Code, ZCode and Qwen. Dropping the quotes breaks paths with spaces, and the args form broke ZCode (ticket 286). Options: a Qwen-only hooks file, or an upstream Qwen report. The grey-matter extension uses the same command form and is probably affected too, not tested.
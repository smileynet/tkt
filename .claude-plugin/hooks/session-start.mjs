#!/usr/bin/env node
// Claude SessionStart context. Usage: node session-start.mjs < hook-input.json
import { readFileSync, statSync } from "node:fs";
import { isAbsolute, join } from "node:path";
import { ticketContext } from "./ticket-context.mjs";

try {
  const input = JSON.parse(readFileSync(0, "utf8"));
  const root = process.env.QWEN_PROJECT_DIR || process.env.CLAUDE_PROJECT_DIR;
  if (input.hook_event_name !== "SessionStart" || !root || !isAbsolute(root)) process.exit(0);
  try {
    if (!statSync(join(root, ".tickets")).isDirectory()) process.exit(0);
  } catch (error) {
    if (error.code === "ENOENT") process.exit(0);
    throw error;
  }
  const context = ticketContext(root);
  if (!context) process.exit(0);
  // ZCode parses hook stdout as a strict hookEventName JSON union and discards
  // plain text; Claude Code injects plain stdout directly. ZCode also sets the
  // CLAUDE_* tokens, so a ZCODE_* token is the host discriminator.
  if (process.env.ZCODE_SESSION_ID || process.env.ZCODE_PLUGIN_ROOT) {
    console.log(JSON.stringify({ hookEventName: "SessionStart", additionalContext: context }));
  } else {
    console.log(context);
  }
} catch (error) {
  console.error(`tkt SessionStart: ${error.message}`);
  process.exit(1);
}

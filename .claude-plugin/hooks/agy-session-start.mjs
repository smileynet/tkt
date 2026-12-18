#!/usr/bin/env node
// Antigravity SessionStart context. Usage: node ./hooks/agy-session-start.mjs < hook-input.json
import { readFileSync, statSync } from "node:fs";
import { isAbsolute, join } from "node:path";
import { ticketContext } from "./ticket-context.mjs";

function findTicketRoot(paths) {
  const roots = new Set();
  for (const candidate of paths) {
    if (typeof candidate !== "string" || !isAbsolute(candidate)) continue;
    try {
      if (statSync(join(candidate, ".tickets")).isDirectory()) roots.add(candidate);
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
    }
  }
  if (roots.size > 1) console.error("tkt: multiple ticket roots, skipping ambiguous startup summary");
  return roots.size === 1 ? [...roots][0] : null;
}

try {
  const raw = readFileSync(0, "utf8").trim();
  const input = raw ? JSON.parse(raw) : {};
  const candidates = Array.isArray(input.workspacePaths) ? input.workspacePaths : [];
  const root = findTicketRoot(candidates);
  if (!root) process.exit(0);
  const context = ticketContext(root);
  if (!context) process.exit(0);
  console.log(JSON.stringify({ injectSteps: [{ systemMessage: { systemMessage: context } }] }));
} catch (error) {
  console.error(`tkt Antigravity SessionStart: ${error.message}`);
  process.exit(1);
}

import { join, delimiter } from "node:path";
import { spawnSync } from "node:child_process";

export function ticketContext(root) {
  // Host PATH wins even when a GUI launch omitted common installation directories.
  const home = process.env.HOME ?? process.env.USERPROFILE;
  const roots = ["/opt/homebrew/bin", "/usr/local/bin"];
  if (home) roots.unshift(join(home, ".cargo", "bin"), join(home, ".local", "bin"));
  const PATH = [process.env.PATH, ...roots].filter(Boolean).join(delimiter);
  const env = { ...process.env, PATH, NO_COLOR: "1", TKT_ADVICE: "0", DO_NOT_TRACK: "1" };
  const sections = [];
  for (const [title, args] of [
    ["frontier", ["ready", "--json"]],
    ["in-progress tickets", ["query", "--status", "in_progress"]],
  ]) {
    const result = spawnSync("tkt", args, { cwd: root, encoding: "utf8", timeout: 5000, maxBuffer: 256 * 1024, env });
    if (result.error?.code === "ENOENT") return null;
    if (result.status !== 0) throw new Error(`tkt ${args.join(" ")} failed`);
    // Successful diagnostics may signal hidden work. Never inject their raw text.
    const warning = result.stderr.trim() ? "Scope incomplete. Check filters and identity with tkt.\n" : "";
    sections.push(`tkt ${title}\n${warning}${result.stdout.trim() || "No visible records."}`);
  }
  return sections.join("\n\n") + "\n\nScoped snapshot only. Recheck the selected ticket before claiming.";
}

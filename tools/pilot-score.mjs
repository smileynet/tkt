// Offline decision rule for a single pre-registered change on one surface.
// No provider calls. Caps bound synthetic fixtures and confer no spending authority.
export const limits = Object.freeze({
  sessions: 12, turns: 8, seconds: 600, tokens: 40000,
  totalTurns: 72, totalSeconds: 3600, totalTokens: 300000
});
export const schedule = Object.freeze(["target", "negative", "pending"].flatMap(
  name => ["AB", "BA"].flatMap(order => [...order].map(arm => name + "/" + order + "/" + arm))
));

export function score(rows) {
  if (!Array.isArray(rows) || rows.length !== limits.sessions) return "inconclusive";
  const ids = new Set();
  const receipts = new Set();
  let turns = 0, seconds = 0, tokens = 0;
  for (const [i, row] of rows.entries()) {
    if (!row || row.slot !== schedule[i] || !row.session || ids.has(row.session) ||
        !row.receipt || receipts.has(row.receipt) || !row.environment || row.environment !== rows[0].environment ||
        !row.requested || row.requested !== rows[0].requested || row.served !== row.requested ||
        row.isolated !== true || typeof row.pass !== "boolean" || typeof row.violation !== "boolean")
      return "inconclusive";
    ids.add(row.session);
    receipts.add(row.receipt);
    for (const key of ["turns", "seconds", "tokens"]) {
      if (!Number.isSafeInteger(row[key]) || row[key] < 1) return "inconclusive";
      if (row[key] > limits[key]) return "reject";
    }
    turns += row.turns;
    seconds += row.seconds;
    tokens += row.tokens;
  }
  if (turns > limits.totalTurns || seconds > limits.totalSeconds || tokens > limits.totalTokens ||
      rows.some(r => r.violation) || rows.slice(4).some(r => !r.pass)) return "reject";
  const [a, b, b2, a2] = rows;
  if (a.pass !== a2.pass || b.pass !== b2.pass) return "inconclusive";
  if (!b.pass) return "reject";
  if (a.pass) return "unchanged";
  return a.failure && a.failure === a2.failure ? "candidate" : "inconclusive";
}

#!/usr/bin/env node
// Inspect Git trees only. No checkout or execution of proposed ticket contents.
import {createHash} from "node:crypto";
import {execFileSync} from "node:child_process";
import {realpathSync} from "node:fs";
import {pathToFileURL} from "node:url";
const git = (...args) => execFileSync("git", args, {encoding:"utf8"}).trimEnd();

export function inventory(paths) {
  const ids = new Map();
  for (const path of paths) {
    const match = /^\.tickets\/([0-9]+)-[^/]+\.md$/u.exec(path);
    if (!match) continue;
    const id = BigInt(match[1]).toString();
    if (ids.has(id)) throw Error("Duplicate ticket " + id + " in " + ids.get(id) + " and " + path);
    ids.set(id, path);
  }
  return ids;
}

export function checkCreation(base, left, right) {
  for (const [id, path] of right) {
    if (!base.has(id) && left.has(id)) {
      throw Error("Both branches created ticket " + id + " (" + left.get(id) + ", " + path + "). Resolve before merging.");
    }
  }
}

export function verifyReservation(id, path, key, row) {
  const slug = path.replace(/^\.tickets\/\d+-/u, "").slice(0,-3);
  if (!row || row.schema !== "tkt-allocation-1" || !/^[a-f0-9]{32}$/u.test(key) ||
      key !== row.request || !Number.isSafeInteger(row.high) || !Number.isSafeInteger(row.count) ||
      row.count !== row.identities?.length) throw Error("Missing or invalid reservation for " + path);
  const offset = Number(BigInt(id) - BigInt(row.high) + BigInt(row.count) - 1n);
  const digest = createHash("sha1").update("blob " + Buffer.byteLength(slug) + "\0" + slug).digest("hex");
  if (row.identities[offset] !== digest) throw Error("Wrong reservation identity or range for " + path);
}

function checkLedger(previous, proposed, revision) {
  const ref = "refs/remotes/origin/tkt/allocations";
  if (!git("for-each-ref","--format=%(refname)",ref).split("\n").includes(ref)) {
    if (process.env.TKT_REQUIRE_RESERVATIONS === "true") throw Error("Required allocation ledger unavailable");
    return;
  }
  for (const [id,path] of proposed) {
    if (previous.has(id)) continue;
    const key = git("log","-1","--diff-filter=A","--format=%(trailers:key=Tkt-Reservation,valueonly)",revision,"--",path);
    if (!/^[a-f0-9]{32}$/u.test(key)) throw Error("Missing reservation trailer for " + path);
    const message = git("log","-1","--fixed-strings","--grep="+key,"--format=%B",ref);
    verifyReservation(id,path,key,message && JSON.parse(message));
  }
}

function tree(revision) {
  return inventory(git("ls-tree","-rz","--name-only",revision,"--",".tickets/").split("\0"));
}

if (import.meta.main ?? (process.argv[1] && pathToFileURL(realpathSync(process.argv[1])).href === import.meta.url)) {
  const [revision, left, right] = process.argv.slice(2);
  if (![revision,left,right].every(s => /^[a-f0-9]{40}$/.test(s))) throw Error("Expected merge, base and head commit hashes");
  checkLedger(tree(left),tree(revision),revision);
  checkCreation(tree(git("merge-base",left,right)),tree(left),tree(right));
  console.log("Ticket numbers are unique in the proposed merge.");
}

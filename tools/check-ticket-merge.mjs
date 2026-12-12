#!/usr/bin/env node
// Inspect Git trees only. No checkout or execution of proposed ticket contents.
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

function tree(revision) {
  return inventory(git("ls-tree","-rz","--name-only",revision,"--",".tickets/").split("\0"));
}

if (import.meta.main ?? (process.argv[1] && pathToFileURL(realpathSync(process.argv[1])).href === import.meta.url)) {
  const [revision, left, right] = process.argv.slice(2);
  if (![revision,left,right].every(s => /^[a-f0-9]{40}$/.test(s))) throw Error("Expected merge, base and head commit hashes");
  tree(revision);
  checkCreation(tree(git("merge-base",left,right)),tree(left),tree(right));
  console.log("Ticket numbers are unique in the proposed merge.");
}

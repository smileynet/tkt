import {test} from "node:test";
import assert from "node:assert/strict";
import {inventory,checkCreation} from "./check-ticket-merge.mjs";
const a=".tickets/01-first.md", b=".tickets/1-other.md";
test("merge guard recognizes padding and ignores non-ticket paths",()=>{
  assert.throws(()=>inventory([a,b]),/Duplicate ticket 1/);
  assert.equal(inventory([a,".tickets/history/01-old.md","docs/01-note.md"]).size,1);
});
test("even identical paths cannot independently allocate the same number",()=>{
  const initial=inventory([a]);
  assert.throws(()=>checkCreation(new Map(),initial,initial),/Both branches/);
  checkCreation(initial,initial,initial);
  checkCreation(initial,initial,inventory([a,".tickets/02-new.md"]));
});

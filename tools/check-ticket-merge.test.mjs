import {test} from "node:test";
import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {inventory,checkCreation,verifyReservation} from "./check-ticket-merge.mjs";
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

test("range position, original identity and request must all match",()=>{
  const key="b".repeat(32);
  const identities=["first","other"].map(s=>createHash("sha1").update("blob 5\0"+s).digest("hex"));
  const row={schema:"tkt-allocation-1",request:key,high:2,count:2,identities};
  verifyReservation("1",a,key,row);
  verifyReservation("2",".tickets/02-other.md",key,row);
  assert.throws(()=>verifyReservation("1",b,key,row),/Wrong reservation/);
  assert.throws(()=>verifyReservation("3",a,key,row),/Wrong reservation/);
  assert.throws(()=>verifyReservation("1",a,"c".repeat(32),row),/invalid reservation/);
  assert.throws(()=>verifyReservation("1",a,key,null),/Missing/);
});

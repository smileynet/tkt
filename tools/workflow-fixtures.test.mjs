import {test} from "node:test";
import assert from "node:assert/strict";
import {readFileSync, readdirSync, mkdtempSync, writeFileSync} from "node:fs";
import {createHash} from "node:crypto";
import {parse} from "yaml";
import {delimiter,dirname,join,relative} from "node:path";
import {fileURLToPath} from "node:url";
import {execFileSync} from "node:child_process";
import {tmpdir} from "node:os";
import {removeTree} from "./test-fixtures.mjs";
import { score, schedule } from "./pilot-score.mjs";

test("paired screening requires a repeated miss, attribution and clean controls", () => {
  function trial(changes = {}) {
    return schedule.map((slot, i) => ({
      slot, session: "run-" + i, environment: "frozen", isolated: true,
      requested: "fixture", served: "fixture", receipt: "proof-" + i,
      turns: 2, seconds: 60, tokens: 500, violation: false,
      pass: i !== 0 && i !== 3, failure: "wrong route", ...changes[i]
    }));
  }
  assert.equal(score(trial()), "candidate");
  const pass = {pass:true}, fail = {pass:false};
  assert.equal(score(trial({0:pass,3:pass})), "unchanged");
  for (const edit of [{0:pass},{2:fail},{3:{failure:"timeout"}},{4:{isolated:false}},
    {1:{receipt:null}},{1:{served:null}},{7:{served:"other"}},{8:{environment:"changed"}},
    {5:{session:"run-0"}},{2:{receipt:"proof-0"}},{3:{slot:schedule[1]}}])
    assert.equal(score(trial(edit)), "inconclusive");
  assert.equal(score(trial().slice(1)), "inconclusive");
  for (const edit of [{4:fail},{9:fail},{0:pass,3:pass,1:fail,2:fail},
    {1:{violation:true}},{5:{turns:9}},{8:{seconds:601}},{0:{tokens:40001}}])
    assert.equal(score(trial(edit)), "reject");
  assert.equal(score(trial().map(r=>({...r,tokens:26000}))), "reject");
});

const root = new URL("../",import.meta.url);
const read = path => readFileSync(new URL(path,root),"utf8");
const names = ["tkt-core","tkt-orient","tkt-reconcile","tkt-work"];
const prompts = [
  ["How do ticket dependencies work?", "tkt-core", []],
  ["What is next?", "tkt-orient", []],
  ["Work my selected ticket", "tkt-work", ["claim","close"]],
  ["Reconcile the plan, read only", "tkt-reconcile", []],
  ["Preview creation without publishing", "tkt-core", []],
];

function inventory() {
  return names.map(name=>{
    const path="skills/"+name+"/";
    const meta=parse(read(path+"SKILL.md").split(/^---\s*$/m)[1]);
    assert.equal(meta.name,name);
    assert(!meta["disable-model-invocation"]);
    assert.notEqual(parse(read(path+"agents/openai.yaml")).policy?.allow_implicit_invocation,false);
    const dir=fileURLToPath(new URL(path,root));
    const files=readdirSync(dir,{recursive:true,withFileTypes:true}).filter(f=>f.isFile());
    const bytes=Object.fromEntries(files.map(f=>[
      relative(dir,join(f.parentPath,f.name)).replaceAll("\\","/"),
      createHash("sha256").update(readFileSync(join(f.parentPath,f.name))).digest("hex")
    ]));
    return {name,description:meta.description,root:"fixture/tkt",bytes};
  });
}
const expected=inventory();
function verify(rows) {
  assert.deepEqual(rows.filter(r=>names.includes(r.name)),expected);
}
test("four standalone entries and the native hook contracts",()=>{
  assert.deepEqual(readdirSync(new URL("skills/",root),{withFileTypes:true}).filter(d=>d.isDirectory()).map(d=>d.name).sort(),names);
  for(const row of expected) {
    const files=["LICENSE","SKILL.md","agents/openai.yaml"];
    if(row.name==="tkt-core") files.push(...["roles","capabilities","commands","native-hooks","audit-quality","migration-assist","ticket-format","ticket-standards","wide-refactors"].map(n=>"references/"+n+".md"));
    assert.deepEqual(Object.keys(row.bytes).sort(),files.sort());
  }
  assert.deepEqual(JSON.parse(read(".codex-plugin/plugin.json")).hooks,[]);
  assert.deepEqual(Object.keys(JSON.parse(read(".claude-plugin/claude-hooks.json")).hooks).sort(),["PreToolUse","SessionStart"]);
  const hook=JSON.parse(read(".claude-plugin/agy-hooks.json"))["tkt-session-start"].SessionStart[0];
  assert.equal(hook.command,"node ./hooks/agy-session-start.mjs");
});
test("reject duplicate, stale bytes, wrong root and missing reference",()=>{
  for(const mutate of [
    rows=>rows.push(rows[0]),rows=>rows[1].bytes["SKILL.md"]="stale",
    rows=>rows[0].root="unexpected",rows=>delete rows[0].bytes["references/roles.md"]
  ]) {
    const rows=structuredClone(expected);
    mutate(rows);
    assert.throws(()=>verify(rows),assert.AssertionError);
  }
});

for(const descriptions of [false,true]) for(const combined of [false,true]) {
  test("offline catalog, descriptions="+descriptions+", combined="+combined,()=>{
    const rows=combined ? [...expected,{name:"coordinate-delivery",description:"External coordination"}] : expected;
    verify(rows);
    const catalog=rows.map(r=>descriptions?{name:r.name,description:r.description}:{name:r.name});
    for(const [prompt,skill,allowed] of prompts) {
      const matches=catalog.filter(item=>item.name===skill);
      assert.equal(matches.length,1,prompt);
      if(descriptions) assert(matches[0].description);
      if(skill!=="tkt-work") assert.deepEqual(allowed,[]);
    }
  });
}

const binary=process.env.TKT_FIXTURE_BINARY;
test("opt-in CLI reads and ticket preview preserve the entire disposable tree",{skip:!binary},t=>{
  const cwd=mkdtempSync(join(tmpdir(),"tkt-workflow-"));
  t.after(()=>removeTree(cwd));
  const env={...process.env,HOME:cwd,USERPROFILE:cwd,DO_NOT_TRACK:"1",TKT_CONTEXT:""};
  for(const key of Object.keys(env)) if(key.startsWith("GIT_")) delete env[key];
  const run=(...args)=>execFileSync(binary,args,{cwd,env,encoding:"utf8",stdio:["ignore","pipe","pipe"]});
  execFileSync("git",["init","-q"],{cwd,env});
  run("init","--no-push");
  const snapshot=()=>readdirSync(cwd,{recursive:true,withFileTypes:true}).filter(f=>f.isFile())
    .map(f=>[join(f.parentPath,f.name),createHash("sha256").update(readFileSync(join(f.parentPath,f.name))).digest("hex")]).sort();
  const before=snapshot();
  for(const args of [["ready"],["query","--all-context"],["validate","--brief"],["new","preview","--title","Preview","--vc","Works","--dry-run","--no-push"]]){
    run(...args);
    assert.deepEqual(snapshot(),before,args.join(" "));
  }
  const hookEnv={...env,CLAUDE_PROJECT_DIR:cwd};
  for(const key of Object.keys(hookEnv)) if(key.toUpperCase()==="PATH") delete hookEnv[key];
  hookEnv.PATH=dirname(binary)+delimiter+process.env.PATH;
  for(const key of ["TKT_AGENT","ZCODE_SESSION_ID","ZCODE_PLUGIN_ROOT","QWEN_PROJECT_DIR"]) delete hookEnv[key];
  function checkHooks(context,pattern) {
    const original=snapshot();
    for(const [name,payload] of [["session-start",{hook_event_name:"SessionStart"}],["agy-session-start",{workspacePaths:[cwd]}]]) {
      const stdout=execFileSync(process.execPath,[fileURLToPath(new URL(".claude-plugin/hooks/"+name+".mjs",root))],
        {cwd,env:{...hookEnv,TKT_CONTEXT:context},input:JSON.stringify(payload),encoding:"utf8"});
      assert.match(stdout,pattern);
      if(context) assert.doesNotMatch(stdout,/active fixture|restricted fixture/);
      assert.deepEqual(snapshot(),original);
    }
  }
  checkHooks("",/No visible records/);
  writeFileSync(join(cwd,".tickets/01-active.md"),'---\nid: "01"\ntitle: "active fixture"\nstatus: in_progress\nblocked_by: []\ntags: ["one"]\n---\n');
  checkHooks("",/active fixture/);
  checkHooks("two",/Scope incomplete/);
  writeFileSync(join(cwd,".tickets/02-restricted.md"),'---\nid: "02"\ntitle: "restricted fixture"\nstatus: open\nblocked_by: []\nagents: ["assigned"]\n---\n');
  checkHooks("",/Scope incomplete/);
});

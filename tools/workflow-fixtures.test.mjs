import {test} from "node:test";
import assert from "node:assert/strict";
import {mkdirSync, symlinkSync, unlinkSync, existsSync, readFileSync, readdirSync, mkdtempSync, writeFileSync} from "node:fs";
import {createHash} from "node:crypto";
import {parse} from "yaml";
import {delimiter,dirname,join,relative} from "node:path";
import {fileURLToPath} from "node:url";
import {execFileSync, spawnSync} from "node:child_process";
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

// Isolate both sides of publication. The observer never reads the writer's refs.
function shared(t, config = "") {
  const dir = mkdtempSync(join(tmpdir(),"tkt-shared-"));
  t.after(()=>removeTree(dir));
  const cwd=join(dir,"writer"), observer=join(dir,"observer");
  const env={...process.env,HOME:dir,USERPROFILE:dir,DO_NOT_TRACK:"1",
    TKT_NO_USER_CONFIG:"1",TKT_UPDATE_CHECK:"0",TKT_CONTEXT:"",TKT_AGENT:"worker"};
  for(const key of Object.keys(env)) if(key.startsWith("GIT_")) delete env[key];
  const run=(at,cmd,...args)=>execFileSync(cmd,args,{cwd:at,env,encoding:"utf8",stdio:"pipe"}).trim();
  const git=(...args)=>run(cwd,"git",...args);
  const cli=(...args)=>run(cwd,binary,...args);
  run(dir,"git","init","-qb","main","writer");
  git("config","user.name","Fixture");
  git("config","user.email","fixture@example.invalid");
  mkdirSync(join(cwd,".tickets"));
  writeFileSync(join(cwd,".tickets/config.toml"),config);
  git("add",".");
  git("commit","-qm","seed");
  run(dir,"git","init","-q","--bare","-b","main","remote.git");
  git("remote","add","origin",join(dir,"remote.git"));
  git("push","-qu","origin","main");
  run(dir,"git","clone","-q","remote.git","observer");
  const observe=(...args)=>run(observer,"git",...args);
  function published(){
    observe("fetch","-q","origin");
    return observe("rev-parse","origin/main");
  }
  function publishOnce(...args){
    const base=published();
    assert.equal(git("rev-parse","HEAD"),base);
    cli(...args,"--no-push");
    const commit=git("rev-parse","HEAD");
    assert.equal(git("rev-parse","HEAD^"),base);
    assert.equal(published(),base);
    // Reject a push before updating the branch, then discard the successful retry's acknowledgement.
    const hook=join(cwd,".git/hooks/pre-push");
    writeFileSync(hook,"#!/bin/sh\nexit 1\n",{mode:0o755});
    assert.throws(()=>git("push","origin","HEAD:main"),/failed to push/);
    unlinkSync(hook);
    assert.equal(published(),base);
    git("push","origin","HEAD:main");
    assert.equal(published(),commit);
    assert.equal(observe("rev-list","--count",base+"..origin/main"),"1");
    return observe("ls-tree","-r","--name-only","origin/main",".tickets").split("\n").filter(p=>p.endsWith(".md"));
  }
  return {dir,cwd,env,cli,git,observe,published,publishOnce};
}

test("creation guidance keeps legacy and mixed writers serial",()=>{
  const core=read("skills/tkt-core/SKILL.md");
  assert.match(core,/one designated creator/);
  assert.match(core,/Never hand-allocate/);
  assert.match(core,/Preview-only requests stop/);
  for(const skill of ["work","reconcile"]){
    const body=read("skills/tkt-"+skill+"/SKILL.md");
    assert.match(body,/concurrent-ticket-creation/);
    assert.doesNotMatch(body,/true.max|manual fallback/i);
  }
});

test("publish new, batch and offline import once per request",{skip:!binary},t=>{
  const {dir,env,cli,git,observe,publishOnce}=shared(t);
  const args=["new","first","--title","First","--vc","First proof","--tags","test"];
  cli(...args,"--dry-run");
  assert.equal(git("status","--porcelain"),"");
  const [first]=publishOnce(...args);
  const ticket=parse(observe("show","origin/main:"+first).split("---")[1]);
  assert.deepEqual(ticket.tags,["test"]);
  assert.deepEqual(ticket.validation_criteria,["First proof"]);
  const files=publishOnce("batch","second:Second","third:Third","--blocked-by",String(ticket.id));
  assert.equal(files.length,3);
  for(const path of files.filter(p=>p!==first))
    assert.deepEqual(parse(observe("show","origin/main:"+path).split("---")[1]).blocked_by,[ticket.id]);

  const preload=join(dir,"provider.cjs");
  symlinkSync(process.execPath,join(dir,process.platform==="win32"?"gh.exe":"gh"));
  writeFileSync(preload,`
    const repo={id:77,full_name:"owner/project",html_url:"https://github.com/owner/project"};
    const issue={id:88,number:1,state:"open",title:"Example",body:"Text",labels:[],assignees:[],
      html_url:repo.html_url+"/issues/1",repository_url:"https://api.github.com/repos/owner/project"};
    process.stdout.write(JSON.stringify(process.argv.some(a=>a.endsWith("/issues"))?[issue]:repo));
    process.exit(0);
  `);
  const key=Object.keys(env).find(k=>k.toLowerCase()==="path");
  env[key]=dir+delimiter+env[key];
  env.NODE_OPTIONS='--require="'+preload.replaceAll("\\","/")+'"';
  env.GH_TOKEN="fixture-invalid";
  env.GH_CONFIG_DIR=dir;
  const request=["import","--github","--repo","owner/project"];
  assert.equal(publishOnce(...request).length,4);
  const accepted=git("rev-parse","HEAD");
  cli(...request);
  assert.equal(git("rev-parse","HEAD"),accepted);
});

test("supported reservation survives interruption without a second allocation",{skip:!binary},t=>{
  const {cwd,cli,git}=shared(t,'[allocation]\nmode="reserve"\n');
  if(!JSON.parse(cli("capabilities","-o","json")).commands.allocation)
    return t.skip("legacy writer lacks allocation");
  cli("allocation","--init","10");
  const lock=join(cwd,".git/index.lock");
  writeFileSync(lock,"");
  assert.throws(()=>cli("new","resume"));
  const ledger=()=>git("ls-remote","origin","refs/heads/tkt/allocations");
  const receipt=readFileSync(join(cwd,".git/tkt-reservation.json"));
  const accepted=ledger();
  assert(accepted && receipt.length);
  unlinkSync(lock);
  const ticket=join(cwd,".tickets/11-resume.md");
  if(existsSync(ticket)) unlinkSync(ticket);
  assert.throws(()=>cli("new","different"));
  cli("new","resume");
  assert(existsSync(ticket));
  assert.equal(ledger(),accepted);
  assert(!existsSync(join(cwd,".git/tkt-reservation.json")));
});

test("stale selection suppresses claim even when a direct preview would succeed",{skip:!binary},t=>{
  const {cwd,env,cli,git,publishOnce,observe}=shared(t);
  const paths=publishOnce("batch","first:First","selected:Selected","other:Other","--tags","blue");
  const path=paths.find(p=>p.endsWith("-selected.md"));
  const readTicket=()=>parse(readFileSync(join(cwd,path),"utf8").split("---")[1]);
  const {id}=readTicket();
  const ready=()=>cli("ready","-o","json").split("\n").filter(Boolean).map(row=>JSON.parse(row));
  assert(ready().some(row=>row.id===id));
  const machine=new Set(['local']);
  let calls=0;
  function start(){
    const current=readTicket();
    if(current.status==="in_progress") return current.assignee===env.TKT_AGENT?"resume":"stop";
    const row=ready().find(r=>r.id===id);
    if(current.requires?.some(r=>!machine.has(r))) return "stop";
    if(!row || row.pending_blockers.length || (row.assignee && row.assignee!==env.TKT_AGENT)) return "stop";
    calls++;
    publishOnce("claim",id);
    return "claimed";
  }
  const original=readFileSync(join(cwd,path),"utf8");
  const first=parse(readFileSync(join(cwd,paths.find(p=>p.endsWith("-first.md"))),"utf8").split("---")[1]).id;
  const change=(p,text)=>{
    writeFileSync(join(cwd,p),text);
    git("add",p);
    git("commit","-qm","change eligibility");
    git("push","-q");
  };
  change(path,original.replace("blocked_by: []",'blocked_by: ["'+first+'"]'));
  assert.match(cli("claim",id,"--dry-run","--no-push"),/would claim/i);
  assert.equal(start(),"stop");
  for(const field of ['requires: ["absent"]','assignee: "someone-else"','agents: ["other"]']){
    change(path,original.replace("status: open","status: open\n"+field));
    assert.equal(start(),"stop",field);
  }
  change(path,original);
  env.TKT_CONTEXT="red";
  assert.equal(start(),"stop");
  env.TKT_CONTEXT="blue";
  const other=paths.find(p=>p.endsWith("-other.md"));
  const child=readFileSync(join(cwd,other),"utf8");
  change(other,child.replace("status: open",'status: open\nparent: "'+id+'"'));
  assert.equal(start(),"stop");
  assert.equal(calls,0);
  change(other,child);
  assert.equal(start(),"claimed");
  const remote=parse(observe("show","origin/main:"+path).split("---")[1]);
  assert.equal(remote.assignee,"worker");
  assert.equal(remote.status,"in_progress");
  assert.equal(start(),"resume");
  env.TKT_AGENT="another";
  assert.equal(start(),"stop");
  assert.equal(calls,1);
});

test("guidance verifies unconfirmed findings regardless of attribution",()=>{
  const work=read("skills/tkt-work/SKILL.md");
  assert.match(work,/every unconfirmed finding/i);
  assert.match(work,/unattributed/);
  assert.match(work,/confirmed, rejected or obsolete/);
  assert.doesNotMatch(work,/If .Reporter: Codex/);
  for(const file of ["skills/tkt-core/SKILL.md","skills/tkt-core/references/audit-quality.md",
    "skills/tkt-orient/SKILL.md","src/commands/init.rs","src/commands/manual.md","rules/tickets.md"]){
    assert.doesNotMatch(read(file),/close [^\n]*--force --resolution|--check-all. cleanup|someone else got there first/);
  }
});

for(const mode of ["true","warn"]) test("one checkbox, two criteria, evidence policy "+mode,{skip:!binary},t=>{
  const {cwd,env,cli,git,observe,published,publishOnce}=shared(t,'[close]\nallow_force=false\nrequire_validation_evidence="'+mode+'"\n');
  const [path]=publishOnce("new","verify","--title","Verify","--body","## Acceptance criteria\n- [ ] Verify fixture",
    "--vc","Contains title","--vc","One checkbox");
  const body=readFileSync(join(cwd,path),"utf8");
  const {id,validation_criteria,title}=parse(body.split("---")[1]);
  assert.equal(title,"Verify");
  assert.equal(validation_criteria.length,2);
  assert.equal(body.match(/- \[ \]/g).length,1);
  const revision=published();
  const args=["close",id,"--check-all","--resolution","Verified title and checkbox"];
  if(mode==="true") assert.throws(()=>cli(...args,"--dry-run"),/evidence/i);
  else {
    const preview=spawnSync(binary,[...args,"--dry-run"],{cwd,env,encoding:"utf8"});
    assert.equal(preview.status,0,preview.stderr);
    assert.match(preview.stdout+preview.stderr,/evidence/i);
  }
  assert.equal(git("rev-parse","HEAD"),revision);
  publishOnce(...args,"--evidence",revision+" title Verify","--evidence",revision+" one checkbox");
  const closed=observe("show","origin/main:"+path);
  assert.match(closed,/status: done/);
  assert(closed.includes(revision+" title Verify") && closed.includes(revision+" one checkbox"));
  assert.equal(closed.match(/^## Resolution/gm).length,1);
  const replacement=publishOnce("new","replacement","--title","Replacement");
  const prior=publishOnce("new","prior","--title","Prior").find(p=>p.endsWith("-prior.md"));
  const idOf=p=>parse(observe("show","origin/main:"+p).split("---")[1]).id;
  publishOnce("cancel",idOf(prior),"--reason","superseded","--by",idOf(replacement.find(p=>p.endsWith("-replacement.md"))),"--note","Moved to replacement");
  const retired=observe("show","origin/main:"+prior);
  assert.match(retired,/status: cancelled/);
  assert.doesNotMatch(retired,/^## Resolution/m);
});

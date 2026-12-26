import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { parse } from "yaml";
import { ciRegistry, ciReleaseApi, publisherOptions, retryReads, stagedLocations } from "./publish-reviewed.mjs";
import { reconcileGithubRelease } from "./release-publish.mjs";
import { dispatchPublication, publicationDispatchApi } from "./dispatch-publication.mjs";
import { removeTree } from "./test-fixtures.mjs";

const repo = dirname(dirname(fileURLToPath(import.meta.url)));
const args = () => ["--repo", "/candidate", "--review-repo", "/review", "--review-sha", "a".repeat(40), "--index", "docs/releases/example/index.json", "--development-out", "/development", "--cargo", "/cargo", "--rustc", "/rustc"];
test("publisher CLI rejects overrides and defers reading its credential", () => {
  let reads = 0;
  const env = { get RELEASE_CARGO_TOKEN() { reads++; return "fixture-only"; } };
  const result = publisherOptions(args(), env);
  assert.equal(result.artifacts, stagedLocations(result).artifacts); assert.equal(reads, 0);
  assert.equal(result.getToken(), "fixture-only"); assert.equal(reads, 1);
  for (const extra of [["--token", "override"], ["--execute", "--dry-run"], ["--index", "../escape"]]) assert.throws(() => publisherOptions([...args(), ...extra]), /option|arguments/);
  for (const index of ["../escape", "/absolute", "path//index.json", "path/./index.json"]) assert.throws(() => stagedLocations({ reviewRepo: "/review", index }), /index path/);
});
test("publisher workflow is manual, serialized, defaults to planning and isolates credentials", () => {
  const workflow = parse(readFileSync(join(repo, ".github/workflows/publish.yml"), "utf8"));
  assert.deepEqual(Object.keys(workflow.on), ["workflow_dispatch"]);
  assert.equal(workflow.on.workflow_dispatch.inputs.execute.default, false);
  assert.equal(workflow.on.workflow_dispatch.inputs.retry_unconfirmed.default, false);
  assert.equal(workflow.on.workflow_dispatch.inputs.immutable_confirmed.default, false);
  assert.deepEqual(workflow.concurrency, { group: "tkt-release-publisher", "cancel-in-progress": false });
  const job = workflow.jobs.publish; assert.equal(job["runs-on"], "ubuntu-22.04");
  const checkouts = job.steps.filter((step) => step.uses?.startsWith("actions/checkout@"));
  assert.equal(checkouts.length, 2); assert.ok(checkouts.every((step) => step.with["persist-credentials"] === false));
  assert.equal(checkouts[0].with.ref, "${{ github.sha }}"); assert.equal(checkouts[1].with.ref, "${{ inputs.review_sha }}");
  const secretSteps = job.steps.filter((step) => step.env?.RELEASE_CARGO_TOKEN);
  assert.equal(secretSteps.length, 1); assert.match(secretSteps[0].run, /publish-reviewed\.mjs/);
  assert.ok(secretSteps[0].run.indexOf('-z "$RELEASE_CARGO_TOKEN"') < secretSteps[0].run.indexOf("publish-reviewed.mjs"));
  assert.ok(job.steps.filter((step) => step.run?.includes("npm ci")).every((step) => !step.env?.RELEASE_CARGO_TOKEN));
  assert.doesNotMatch(job.steps.map((step) => step.run ?? "").join("\n"), /cargo publish|gh release create|git push/);
});
test("publisher and nonpublishing product probe share the complete toolchain", () => {
  const action = parse(readFileSync(join(repo, ".github/actions/publication-toolchain/action.yml"), "utf8"));
  const steps = action.runs.steps;
  const mise = steps.find(step => step.uses?.startsWith("jdx/mise-action@"));
  assert.equal(mise.with.version, "2026.10.18"); assert.equal(mise.with.persist_github_token, false);
  const rust = steps.find(step => step.uses?.startsWith("dtolnay/rust-toolchain@"));
  assert.equal(rust.with.toolchain, "1.99.1");
  assert.deepEqual(rust.with.components.split(/,\s*/), ["rustfmt", "clippy"]);
  assert.ok(steps.some(step => step.run?.includes("v0.32.0/cargo-dist-installer.sh")));
  for (const file of ["publish.yml", "publication-product-probe.yml"]) {
    const workflow = parse(readFileSync(join(repo, ".github/workflows", file), "utf8"));
    assert.ok(Object.values(workflow.jobs).every(job => job.steps.some(step => step.uses === "./candidate/.github/actions/publication-toolchain")));
  }
  const source = readFileSync(join(repo, ".github/workflows/publication-product-probe.yml"), "utf8"), probe = parse(source);
  assert.deepEqual(probe.permissions, { contents: "read" });
  assert.doesNotMatch(source, /secrets\.|publish-reviewed\.mjs|gh auth|git push|cargo publish/);
  assert.match(source, /prepareDevelopment\(/);
});
async function fixture(fn) {
  const root = mkdtempSync(join(tmpdir(), "tkt publication dispatch ")), review = join(root, "review"); mkdirSync(review);
  const branch = "refs/heads/codex/release-tkt-0.5.0-fixture";
  const candidate = { repository: "smileynet/tkt", candidateSha: "a".repeat(40), staging: { ci: { repositoryId: 11 }, publication: { workflowSha: "a".repeat(40), workflowId: 12, branch, tagObject: "b".repeat(40), tagRecord: "fixture" } } };
  const state = { calls: 0, run: null, fail: false, invisible: false };
  const options = { mode: "dispatch", reviewRepo: review, reviewSha: "c".repeat(40), index: "docs/releases/example/index.json", state: join(root, "dispatch.json") };
  const api = {
    workflow: async () => ({ id: 12, path: ".github/workflows/publish.yml", state: "active" }),
    ref: async () => ({ ref: branch, object: { type: "commit", sha: candidate.candidateSha } }),
    immutableEnabled: async () => true,
    dispatch: async (repository, id, body) => { state.calls++; assert.equal(body.inputs.immutable_confirmed, true); assert.equal(repository, "smileynet/tkt"); assert.equal(id, 12); assert.equal(body.inputs.execute, true); state.run = { id: 17, head_sha: candidate.candidateSha, head_branch: branch.slice(11), event: "workflow_dispatch", workflow_id: 12, path: ".github/workflows/publish.yml", display_title: `Publish reviewed tkt ${body.inputs.request_id}`, repository: { full_name: "smileynet/tkt", id: 11 }, head_repository: { id: 11 }, status: "queued", conclusion: null }; if (state.fail) throw Error("response lost"); return { workflow_run_id: 17 }; },
    runs: async () => state.run && !state.invisible ? [structuredClone(state.run)] : [],
  };
  const services = { api, actions: { run: async () => structuredClone(state.run) }, readCandidate: async () => structuredClone(candidate), checkReview: () => {} };
  try { await fn({ root, options, state, candidate, services, run: (extra = {}) => dispatchPublication({ ...options, ...extra }, services) }); }
  finally { removeTree(root); }
}
test("CI trusts only an explicit immutable-releases confirmation and never reads the setting", () => {
  const api = { tag: () => {}, immutableEnabled: () => assert.fail("a job token cannot read this") };
  const confirmed = publisherOptions([...args(), "--immutable-confirmed"]);
  assert.equal(ciReleaseApi(confirmed, { api }).immutableEnabled(), true);
  assert.equal(ciReleaseApi(publisherOptions(args()), { api }).immutableEnabled(), false);
  assert.equal(ciReleaseApi(confirmed, { api }).tag, api.tag);
});
test("CI proves write access before trusting that no draft release exists", async () => {
  const calls = [], reply = (allowed) => (args) => {
    calls.push(args);
    if (args.includes("POST")) return allowed ? { status: 0, stdout: '{"name":"","body":""}' } : { status: 1, stdout: "" };
    return { status: 0, stdout: '[[{"id":1}],[{"id":2}]]' };
  };
  const ci = ciReleaseApi({}, { api: {}, run: reply(true) });
  assert.deepEqual((await ci.releases("smileynet/tkt")).map((release) => release.id), [1, 2]);
  await ci.releases("smileynet/tkt");
  assert.deepEqual(calls.map((args) => args.find((arg) => arg.startsWith("repos/"))), ["repos/smileynet/tkt/releases/generate-notes", ...Array(2).fill("repos/smileynet/tkt/releases?per_page=100")]);
  await assert.rejects(ciReleaseApi({}, { api: {}, run: reply(false), sleep() {} }).releases("smileynet/tkt"), /release request failed/);
  await assert.rejects(ci.releases("other/repo"), /repository/);
});
test("CI uploads from a file, because GitHub refuses an upload without a length", async () => {
  let sent, path, reads = 0;
  const run = (args) => { path = args[args.indexOf("--input") + 1]; sent = readFileSync(path, "utf8"); assert.ok(args.at(-1).endsWith("/releases/7/assets?name=a%20b.txt")); return { status: 0, stdout: '{"id":9}' }; };
  const shown = [{ name: "a b.txt", state: "uploaded", digest: "sha256:x" }];
  const ci = ciReleaseApi({ execute: true }, { api: { assets: () => (reads += 1) > 2 ? shown : [] }, run, wait: async () => {} });
  assert.equal(ci.upload("smileynet/tkt", 7, { name: "a b.txt", bytes: Buffer.from("asset") }).id, 9);
  assert.equal(sent, "asset"); assert.equal(existsSync(path), false);
  assert.deepEqual(await ci.assets("smileynet/tkt", 7), shown); assert.equal(reads, 3);
  assert.throws(() => ciReleaseApi({}, { api: {}, run }).upload("smileynet/tkt", 7, { name: "a", bytes: Buffer.from("a") }), /read-only/);
});
test("CI repeats a failed read but never a write", () => {
  const tries = (args, failures) => { let calls = 0; const result = retryReads(() => ({ status: (calls += 1) > failures ? 0 : 1 }), () => {})(args); return [calls, result.status]; };
  assert.deepEqual(tries(["api", "--method", "GET", "repos/x"], 1), [2, 0]);
  assert.deepEqual(tries(["api", "--method", "GET", "repos/x"], 9), [4, 1]);
  for (const method of ["POST", "PATCH"]) assert.deepEqual(tries(["api", "--method", method, "repos/x/releases"], 1), [1, 1]);
});
test("CI waits for a sent crate to reach the cached index, and only then", async () => {
  let reads = 0, showsAfter = Infinity;
  const base = { inspect: async (version) => { if ((reads += 1) === 1) throw new Error("one failed read"); return { phase: reads > showsAfter ? "published" : "missing", version }; } };
  const ci = ciRegistry({ registry: base, wait: async () => {}, prepare: async () => ({ evidence: 1, publish: async () => "sent", close() {} }) });
  assert.equal((await ci.registry.inspect("0.6.0")).phase, "missing"); assert.equal(reads, 2);
  const prepared = await ci.prepareUpload({});
  showsAfter = 5;
  assert.equal(await prepared.publish({}), "sent");
  assert.equal((await ci.registry.inspect("0.6.0")).phase, "published"); assert.equal(typeof prepared.close, "function");
});
test("CI finishes a release while GitHub's release list lags behind", async () => {
  const bytes = Buffer.from("asset"), sha256 = createHash("sha256").update(bytes).digest("hex"), sha = "a".repeat(40);
  const candidate = { product: "tkt", version: "0.6.0", candidateSha: sha, repository: "smileynet/tkt", title: "tkt 0.6.0", notes: "Notes\n", assets: [{ name: "a.txt", bytes, size: bytes.length, sha256 }], gates: { status: "pass", candidateSha: sha, product: "tkt", version: "0.6.0", pending: [] } };
  let release, lag = 2;
  const assets = [], calls = [];
  const run = (args) => {
    const method = args[args.indexOf("--method") + 1], path = args.find((arg) => arg.includes("repos/smileynet/tkt/releases")), field = (name) => args.find((arg) => arg.startsWith(`${name}=`))?.slice(name.length + 1);
    calls.push(`${method} ${path}`);
    let reply = {};
    if (path.startsWith("https://uploads")) assets.push(reply = { id: 9, name: "a.txt", state: "uploaded", size: bytes.length, digest: `sha256:${sha256}` });
    else if (path.endsWith("?per_page=100")) reply = [[]]; // the list never catches up
    else if (method === "POST" && path.endsWith("/releases")) reply = release = { id: 7, tag_name: field("tag_name"), name: field("name"), body: field("body"), draft: field("draft") === "true", immutable: false };
    else if (method === "PATCH") release.publishing = true;
    else if (path.endsWith("/releases/7")) { if (release.publishing && (lag -= 1) < 0) Object.assign(release, { draft: false, immutable: true }); reply = { ...release }; }
    return { status: 0, stdout: JSON.stringify(reply) };
  };
  const api = { tag: () => ({ sha, annotated: true, objectSha: sha }), assets: () => [...assets] };
  const result = await reconcileGithubRelease({ candidate, publisher: "cargo-dist", execute: true, api: ciReleaseApi({ execute: true, immutableConfirmed: true }, { api, run, wait: async () => {} }) });
  assert.deepEqual([result.phase, result.releaseId, result.immutable], ["published", 7, true]);
  assert.equal(calls.filter((entry) => entry === "POST repos/smileynet/tkt/releases").length, 1);
});
test("mutable releases stop both the plan and the dispatch before an attempt", () => fixture(async (f) => {
  f.services.api.immutableEnabled = async () => false;
  for (const extra of [{ mode: "plan" }, { execute: true }]) await assert.rejects(f.run(extra), /immutable releases/);
  assert.equal(f.state.calls, 0);
}));
test("local dispatch defaults to a read-only plan", () => fixture(async (f) => {
  assert.equal((await f.run()).mode, "dry-run"); assert.equal(f.state.calls, 0);
}));
test("dispatch saves intent before POST and replay observes without sending another request", () => fixture(async (f) => {
  const dispatch = f.services.api.dispatch;
  f.services.api.dispatch = async (...args) => { assert.equal(JSON.parse(readFileSync(f.options.state)).attempted, true); return dispatch(...args); };
  const result = await f.run({ execute: true }); assert.equal(result.runId, 17); assert.equal(result.phase, "queued");
  assert.equal((await f.run({ execute: true })).runId, 17); assert.equal(f.state.calls, 1);
  f.state.run.status = "completed"; f.state.run.conclusion = "success";
  const done = await f.run({ mode: "observe" }); assert.equal(done.status, "pass"); assert.equal(done.publication, "not-certified-by-dispatch-status");
}));
test("lost dispatch response is correlated without redispatching", () => fixture(async (f) => {
  f.state.fail = true; assert.equal((await f.run({ execute: true })).runId, 17);
  await f.run({ execute: true }); assert.equal(f.state.calls, 1);
}));
test("unknown response with no visible run remains uncertain, then observes the same request", () => fixture(async (f) => {
  f.state.fail = true; f.state.invisible = true;
  assert.equal((await f.run({ execute: true })).phase, "dispatch-unconfirmed");
  assert.equal((await f.run({ execute: true })).phase, "dispatch-unconfirmed"); assert.equal(f.state.calls, 1);
  f.state.invisible = false; assert.equal((await f.run({ mode: "observe" })).runId, 17);
}));
test("changed review, foreign run and failed run cannot report successful publication", () => fixture(async (f) => {
  await f.run({ execute: true });
  await assert.rejects(f.run({ execute: true, reviewSha: "d".repeat(40) }), /changed reviewed/);
  f.state.run.head_sha = "f".repeat(40); await assert.rejects(f.run({ mode: "observe" }), /differs/);
  f.state.run.head_sha = f.candidate.candidateSha; f.state.run.status = "completed"; f.state.run.conclusion = "failure";
  assert.equal((await f.run({ mode: "observe" })).status, "fail"); assert.equal(f.state.calls, 1);
}));
test("dispatch API uses typed POST bodies and paginated GETs only", () => {
  const calls = [], api = publicationDispatchApi({ run: (args, input) => { calls.push({ args, input }); return { status: 0, stdout: args.includes("--paginate") ? JSON.stringify([{ workflow_runs: [] }]) : '{"workflow_run_id":17}' }; } });
  api.dispatch("smileynet/tkt", 12, { ref: "candidate", inputs: { execute: true } }); api.runs("smileynet/tkt", 12, "candidate");
  assert.equal(calls[0].args[calls[0].args.indexOf("--method") + 1], "POST"); assert.equal(JSON.parse(calls[0].input).inputs.execute, true);
  assert.ok(calls[1].args.includes("--paginate")); assert.throws(() => api.workflow("other/repo", 12), /target/);
});

test("moved candidate branch refuses dispatch before recording an attempt", () => fixture(async (f) => {
  f.services.api.ref = async () => ({ ref: f.candidate.staging.publication.branch, object: { type: "commit", sha: "f".repeat(40) } });
  await assert.rejects(f.run({ execute: true }), /remote dispatch branch differs/); assert.equal(f.state.calls, 0);
}));

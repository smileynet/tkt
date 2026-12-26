#!/usr/bin/env node
// Execute the sole CI publisher against a separate, pinned staging review checkout.
// Usage: node tools/publish-reviewed.mjs --repo DIR --review-repo DIR --review-sha SHA
//   --index FILE --development-out DIR --cargo FILE --rustc FILE [--execute] [--immutable-confirmed]
//   [--retry-unconfirmed]
import { spawnSync } from "node:child_process";
import { mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { git, requireGithubRemote } from "./release-git.mjs";
import { ReleaseError } from "./release-version.mjs";
import { publishTktCi } from "./release-tkt-ci.mjs";
import { publicationFailure } from "./release-publish.mjs";
import { githubReleaseApi } from "./release-github.mjs";

export function stagedLocations({ reviewRepo, index }) {
  if (typeof index !== "string" || !/^[A-Za-z0-9][A-Za-z0-9._/-]*$/.test(index) || index.split("/").some((part) => !part || part === "." || part === "..")) throw new ReleaseError("invalid staged index path");
  const base = resolve(reviewRepo, dirname(index));
  return { artifacts: resolve(base, "tkt/artifacts"), evidence: resolve(base, "tkt/evidence") };
}
export function publisherOptions(args, env = process.env) {
  const options = {};
  while (args.length) {
    const key = args.shift();
    if (["--execute", "--dry-run", "--immutable-confirmed", "--retry-unconfirmed"].includes(key)) options[key.slice(2).replace(/-([a-z])/g, (_, c) => c.toUpperCase())] = true;
    else if (["--repo", "--review-repo", "--review-sha", "--index", "--development-out", "--cargo", "--rustc"].includes(key) && args.length) {
      const name = key.slice(2).replace(/-([a-z])/g, (_, c) => c.toUpperCase());
      if (options[name] !== undefined) throw new ReleaseError(`duplicate option: ${key}`);
      options[name] = args.shift();
    } else throw new ReleaseError(`unknown/incomplete publication option: ${key}`);
  }
  if (["repo", "reviewRepo", "reviewSha", "index", "developmentOut", "cargo", "rustc"].some((key) => !options[key]) || !/^[a-f0-9]{40}$/.test(options.reviewSha) || !/^[A-Za-z0-9][A-Za-z0-9._/-]*$/.test(options.index) || options.index.split("/").some((part) => !part || part === "." || part === "..") || (options.execute && options.dryRun)) throw new ReleaseError("invalid/incomplete publication arguments");
  Object.assign(options, stagedLocations(options));
  options.context = { event: env.GITHUB_EVENT_NAME, repository: env.GITHUB_REPOSITORY, sha: env.GITHUB_SHA, ref: env.GITHUB_REF, workflowRef: env.GITHUB_WORKFLOW_REF, runId: Number(env.GITHUB_RUN_ID), attempt: Number(env.GITHUB_RUN_ATTEMPT) };
  options.getToken = () => {
    const token = env.RELEASE_CARGO_TOKEN;
    if (!token) throw new ReleaseError("release credential is unavailable");
    return token;
  };
  return options;
}
const gh = (args) => spawnSync("gh", args, { encoding: "utf8", maxBuffer: 32 * 1024 * 1024, env: { ...process.env, GH_HOST: "github.com", GH_PROMPT_DISABLED: "1" } });
// Replace three calls that fail in the publishing job, observed on GitHub 2026-12-26:
// - The immutable-releases setting needs administrator access, so the owner's dispatcher reads
//   it and says so. The published release must still report itself immutable.
// - GitHub reports push: false for every job token. Drafts are hidden without write access, so
//   prove it with a request that needs contents: write and changes nothing.
// - gh sends piped input without a length, which the upload host refuses, so upload from a file.
export function ciReleaseApi(options, { api = githubReleaseApi({ execute: options.execute === true }), run = gh } = {}) {
  const call = (args) => {
    const result = run(["api", "--hostname", "github.com", "-H", "X-GitHub-Api-Version: 2026-03-10", ...args]);
    if (result.error || result.status !== 0) throw new ReleaseError("GitHub release request failed; inspect remote state before resuming");
    return JSON.parse(result.stdout);
  };
  let writable = false;
  return {
    ...api,
    immutableEnabled: () => options.immutableConfirmed === true,
    releases(repository) {
      if (repository !== "smileynet/tkt") throw new ReleaseError("invalid tkt release repository");
      if (!writable) call(["--method", "POST", `repos/${repository}/releases/generate-notes`, "-f", "tag_name=v0.0.0"]);
      writable = true;
      const pages = call(["--method", "GET", "--paginate", "--slurp", `repos/${repository}/releases?per_page=100`]);
      if (!Array.isArray(pages) || pages.some((page) => !Array.isArray(page))) throw new ReleaseError("invalid paginated GitHub response");
      return pages.flat();
    },
    upload(repository, releaseId, { name, bytes }) {
      if (options.execute !== true) throw new ReleaseError("GitHub adapter is read-only");
      if (repository !== "smileynet/tkt" || !Number.isSafeInteger(releaseId) || releaseId <= 0) throw new ReleaseError("invalid tkt release upload");
      const folder = mkdtempSync(join(tmpdir(), "tkt-release-upload-")), file = join(folder, "asset");
      try {
        writeFileSync(file, bytes);
        return call(["--method", "POST", "-H", "Content-Type: application/octet-stream", "--input", file, `https://uploads.github.com/repos/${repository}/releases/${releaseId}/assets?name=${encodeURIComponent(name)}`]);
      } finally { rmSync(folder, { recursive: true, force: true }); }
    },
  };
}
export async function runPublisher(options, services) {
  const review = realpathSync.native(options.reviewRepo), repo = realpathSync.native(options.repo);
  if (review === repo || git(review, ["rev-parse", "HEAD"]).trim() !== options.reviewSha || git(review, ["status", "--porcelain=v1", "-z"])) throw new ReleaseError("review must be a separate clean checkout at the pinned review commit");
  requireGithubRemote({ repo: review, repository: "smileynet/grey-matter" });
  return publishTktCi(options, { api: ciReleaseApi(options), ...services });
}
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try { console.log(JSON.stringify(await runPublisher(publisherOptions(process.argv.slice(2))), null, 2)); }
  catch (error) { console.log(JSON.stringify(publicationFailure(error))); process.exitCode = error instanceof ReleaseError ? 1 : 2; }
}

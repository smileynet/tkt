// GitHub.com adapter for the release reconciler; writes require explicit opt-in.
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ReleaseError } from "./release-version.mjs";

const pause = (ms) => new Promise((done) => setTimeout(done, ms));
const pauseSync = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);

// One failed read must not stop a publication after main and the tag are public. A write is
// never repeated: its outcome is unknown. generate-notes is a POST that changes nothing.
export function retryReads(run, sleep = pauseSync) {
  return (args, input) => {
    const read = args[args.indexOf("--method") + 1] === "GET" || args.some((arg) => arg.endsWith("/releases/generate-notes"));
    let result = run(args, input);
    for (const delay of read ? [2000, 5000, 15000] : []) {
      if (!result.error && result.status === 0) break;
      sleep(delay);
      result = run(args, input);
    }
    return result;
  };
}

export function githubReleaseApi({ execute = false, sleep, wait = pause, run = (args, input) => spawnSync("gh", args, { input, encoding: "utf8", maxBuffer: 32 * 1024 * 1024, env: { ...process.env, GH_HOST: "github.com", GH_PROMPT_DISABLED: "1" } }) } = {}) {
  if (typeof execute !== "boolean") throw new ReleaseError("GitHub execution mode must be boolean");
  run = retryReads(run, sleep);
  const repository = (repo) => {
    if (typeof repo !== "string" || !/^[A-Za-z0-9][A-Za-z0-9_.-]*\/[A-Za-z0-9][A-Za-z0-9_.-]*$/.test(repo)) throw new ReleaseError("invalid GitHub repository");
    return `repos/${repo}`;
  };
  const id = (value) => {
    if (!Number.isSafeInteger(value) || value <= 0) throw new ReleaseError("invalid GitHub release ID");
    return value;
  };
  function invoke(args, input) {
    const result = run(args, input);
    if (result.error || result.status !== 0) throw new ReleaseError("GitHub command failed; inspect remote state before resuming");
    return result.stdout;
  }
  function request(endpoint, { method = "GET", body, file, pages = false } = {}) {
    if (method !== "GET" && !execute) throw new ReleaseError("GitHub adapter is read-only");
    const args = ["api", "--hostname", "github.com", "--method", method, "-H", "Accept: application/vnd.github+json", "-H", "X-GitHub-Api-Version: 2026-03-10"];
    if (pages) args.push("--paginate", "--slurp");
    if (file !== undefined) args.push("-H", "Content-Type: application/octet-stream", "--input", file);
    else if (body !== undefined) args.push("-H", "Content-Type: application/json", "--input", "-");
    args.push(endpoint);
    let result;
    try { result = JSON.parse(invoke(args, body === undefined ? undefined : JSON.stringify(body))); }
    catch (error) {
      if (error instanceof SyntaxError) throw new ReleaseError("invalid JSON from GitHub");
      throw error;
    }
    if (!pages) return result;
    if (!Array.isArray(result) || result.some((page) => !Array.isArray(page))) throw new ReleaseError("invalid paginated GitHub response");
    return result.flat();
  }
  function writable(repo) {
    const result = request(repository(repo));
    if (result?.full_name?.toLowerCase() !== repo.toLowerCase() || result.permissions?.push !== true) throw new ReleaseError("authenticated repository push access is required to discover drafts");
  }
  return {
    wait,
    tag(repo, tag) {
      const base = repository(repo);
      if (typeof tag !== "string" || !/^v[0-9]+\.[0-9]+\.[0-9]+$/.test(tag)) throw new ReleaseError("invalid release tag");
      const ref = request(`${base}/git/ref/tags/${tag}`);
      if (ref?.ref !== `refs/tags/${tag}` || ref.object?.type !== "tag" || !/^[a-f0-9]{40}$/.test(ref.object.sha)) throw new ReleaseError("remote release tag must be annotated");
      const object = request(`${base}/git/tags/${ref.object.sha}`);
      if (object?.sha !== ref.object.sha || object.tag !== tag || object.object?.type !== "commit" || !/^[a-f0-9]{40}$/.test(object.object.sha)) throw new ReleaseError("remote annotated tag identity differs");
      return { sha: object.object.sha, annotated: true, objectSha: ref.object.sha };
    },
    releases(repo) { writable(repo); return request(`${repository(repo)}/releases?per_page=100`, { pages: true }); },
    release(repo, releaseId) { return request(`${repository(repo)}/releases/${id(releaseId)}`); },
    assets(repo, releaseId) { return request(`${repository(repo)}/releases/${id(releaseId)}/assets?per_page=100`, { pages: true }); },
    immutableEnabled(repo) {
      const result = request(`${repository(repo)}/immutable-releases`);
      if (typeof result?.enabled !== "boolean" || typeof result.enforced_by_owner !== "boolean") throw new ReleaseError("unknown repository immutability policy");
      return result.enabled;
    },
    createDraft(repo, { tag, title, notes }) {
      const base = repository(repo);
      if (typeof tag !== "string" || !/^v[0-9]+\.[0-9]+\.[0-9]+$/.test(tag) || typeof title !== "string" || !title.trim() || typeof notes !== "string" || !notes.trim()) throw new ReleaseError("invalid draft identity");
      const created = request(`${base}/releases`, { method: "POST", body: { tag_name: tag, name: title, body: notes, draft: true } });
      if (!Number.isSafeInteger(created?.id) || created.id <= 0 || created.draft !== true || created.tag_name !== tag) throw new ReleaseError("draft creation was not confirmed");
      return created;
    },
    upload(repo, releaseId, { name, bytes }) {
      const base = repository(repo);
      const endpoint = `https://uploads.github.com/${base}/releases/${id(releaseId)}/assets?name=${encodeURIComponent(name)}`;
      // gh sends no Content-Length for piped input, and GitHub rejects such uploads.
      const temporary = mkdtempSync(join(tmpdir(), "release-upload-")), file = join(temporary, "asset");
      try {
        writeFileSync(file, bytes);
        return request(endpoint, { method: "POST", file });
      } finally { rmSync(temporary, { recursive: true, force: true }); }
    },
    publish(repo, releaseId) { return request(`${repository(repo)}/releases/${id(releaseId)}`, { method: "PATCH", body: { draft: false } }); },
  };
}

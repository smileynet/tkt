import {execFileSync} from "node:child_process";
import {parse} from "smol-toml";
import {test} from "node:test";
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {generateStageWorkflow} from "./generate-release-workflow.mjs";
test("real dist generation is deterministic and matches the committed workflow", () => {
  const first = generateStageWorkflow();
  assert.equal(first, generateStageWorkflow());
  assert.equal(first, readFileSync(new URL("../.github/workflows/release.yml", import.meta.url), "utf8"));
});

test("staging selects an available Apple Silicon runner and keeps the five release targets", () => {
  const cwd = new URL("../", import.meta.url);
  const version = parse(readFileSync(new URL("Cargo.toml", cwd), "utf8")).package.version;
  const plan = JSON.parse(execFileSync("dist", ["plan", "--tag", "v" + version, "--output-format=json"], {cwd, encoding:"utf8"}));
  const jobs = plan.ci.github.artifacts_matrix.include;
  assert.deepEqual(jobs.flatMap(job => job.targets).sort(), [
    "aarch64-apple-darwin", "aarch64-unknown-linux-gnu", "x86_64-apple-darwin",
    "x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu",
  ]);
  assert.equal(jobs.find(job => job.host === "aarch64-apple-darwin").runner, "macos-15");
  assert.equal(jobs.find(job => job.host === "x86_64-apple-darwin").runner, "macos-15-intel");
});

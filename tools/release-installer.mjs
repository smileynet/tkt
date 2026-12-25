#!/usr/bin/env node
// Make the Windows installer verify its download. cargo-dist 0.32.0 embeds checksums in
// the shell installer only, so the PowerShell one would install altered or damaged files.
// Usage: node tools/release-installer.mjs STAGE_INPUT
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { ReleaseError } from "./release-version.mjs";

export const INSTALLER = "tkt-installer.ps1";
const ARCHIVE = "tkt-x86_64-pc-windows-msvc.zip";
const download = "  Invoke-DownloadFile -client $wc -url $url -path $dir_path\n";
// .NET directly: Get-FileHash is missing when Windows PowerShell inherits PowerShell 7's module path.
const check = (sha256) => `
  # Added by tkt's tools/release-installer.mjs
  $expected_sha256 = "${sha256}"
  $actual_sha256 = [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash([IO.File]::ReadAllBytes($dir_path))).Replace("-", "").ToLowerInvariant()
  if ($actual_sha256 -ne $expected_sha256) {
    throw "checksum mismatch for $artifact_name (want $expected_sha256, got $actual_sha256)"
  }
`;

const archiveHash = (input) => createHash("sha256").update(readFileSync(join(input, ARCHIVE))).digest("hex");

export function assertVerifiedInstaller(input) {
  if (!readFileSync(join(input, INSTALLER), "utf8").replaceAll("\r\n", "\n").includes(download + check(archiveHash(input)))) {
    throw new ReleaseError(`${INSTALLER} does not verify ${ARCHIVE}`);
  }
}

export function addInstallerCheck(input) {
  const path = join(input, INSTALLER), source = readFileSync(path, "utf8"), script = source.replaceAll("\r\n", "\n");
  const archives = new Set([...script.matchAll(/"artifact_name" = "([^"]+)"/g)].map((match) => match[1]));
  if (archives.size !== 1 || !archives.has(ARCHIVE) || script.split(download).length !== 2 || script.includes("$expected_sha256")) {
    throw new ReleaseError(`unreviewed ${INSTALLER} layout`);
  }
  const patched = script.replace(download, () => download + check(archiveHash(input)));
  writeFileSync(path, source.includes("\r\n") ? patched.replaceAll("\n", "\r\n") : patched);
  assertVerifiedInstaller(input);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    if (process.argv.length !== 3) throw new ReleaseError("usage: release-installer.mjs STAGE_INPUT");
    addInstallerCheck(resolve(process.argv[2]));
    console.log(JSON.stringify({ status: "pass", installer: INSTALLER }));
  } catch (error) { console.error(JSON.stringify({ status: "fail", errors: [error.message] })); process.exitCode = 1; }
}

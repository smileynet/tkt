# tkt 0.5.0 verification checkpoint

**Draft only.** Verification is incomplete. No staging index, publication tag or stable promotion is authorized by this file.

## Candidate

- [Candidate f48e54bb87dca0124b93c59b2ce83741c35c3724](https://github.com/smileynet/tkt/commit/f48e54bb87dca0124b93c59b2ce83741c35c3724) from [main 21152fcfbf610f14c19d11386b1e6db63d594526](https://github.com/smileynet/tkt/commit/21152fcfbf610f14c19d11386b1e6db63d594526).
- [grey-matter 1d57a116ac818d038d36a65b5a76dc387055ce37](https://github.com/smileynet/grey-matter/commit/1d57a116ac818d038d36a65b5a76dc387055ce37) with source tree 21701bbaf2482566a485f6f0a7a1549d98195ff4.
- [Release notes](tkt/release-notes.md) and [plugin checksums](tkt/artifacts/SHA256SUMS). Run `node tools/release-artifacts.mjs verify --out docs/agents/releases/20261212/tkt/artifacts` from this review checkout. Preserve these exact bytes.
- Deferred scope includes tkt #90, #147, #184, #269, #270 and #288. No claim of live Kimi updates or cross-platform Kimi installation.

## Build and tests

[Build-only run 48999981573](https://github.com/smileynet/tkt/actions/runs/48999981573), attempt 1, completed successfully. All five builds passed (Apple Silicon and Intel macOS, Linux arm64 and x86-64, Windows x86-64), along with crate packaging, installer generation and the final seal.

- Workflow ID 330592177. Actions artifact [tkt-sealed-stage-48999981573-1](https://github.com/smileynet/tkt/actions/runs/48999981573/artifacts/16627728095), 10720677 bytes. GitHub reports sha256:48e0043a0bbbf418fd8127c8e0922f087df86dd9c3318b83ab18f13431c76dd3. Expires 2027-03-12T16:50:14Z. Verify the ZIP and inner seal independently before staging.
- Four plugin archive checksums and metadata matched. SHA256SUMS digest 37272e6f25a885545a7c13ce184aa2856316dcbab21b06b1c09295c0ae04971f.
- macOS arm64 passed 63 tooling tests, formatting, Clippy and 548 Rust tests. CLI usage passed across 29 commands. All 22 shared tooling files matched.
- A disposable v0.4.0 migration removed only three legacy links. Preview and repeat removed zero. The original source and three unrelated skill directories remained. This covers migration only.
- Cross-branch number collisions remain possible. Serialize creation on the integration branch and validate proposed merge trees.

## Remaining checks

1. Run the full grey-matter pre-release gate on a host permitted to bind loopback. In the isolated macOS checkout 33 of 34 checks passed. Two dashboard-hub tests failed with `listen EPERM: operation not permitted 127.0.0.1`.
2. Repeat candidate verification from an exact clean checkout with the sealed plugin files and a new evidence directory. Supply the trusted Kimi package validator via `--kimi`. The macOS sandbox denied the nested sandbox before Codex startup with `sandbox_apply: Operation not permitted`. No native install success can be inferred. Record fresh install, upgrade, linked references and catalog results per supported platform. Kimi live work is unavailable before December 20, 2026.
3. Reconcile native, upgrade and compatibility evidence in #300. Keep the earlier runs 48997664650 and 48998899949 excluded. Continue with the six reviewed receipts, full evidence and final audit in #301. Only then use the reviewed publisher for #302. See [release maintenance](../../../releasing.md).

# Standalone workflow baseline, 2026-12-18

Windows x64, source 5cf600555f9c66d893c9df36352b9c1bf6dcd540. Paths below use the invoking user's home and repository root. No global install or model selection was performed.

| Executable | Observed identity | Allocation and draft | Read and preview fixture |
|---|---|---|---|
| `~/.local/bin/tkt.exe` | 0.4.0 af88223 | Unsupported in capabilities | Passed |
| Pinned 0.5.0 f48e54bb87dca0124b93c59b2ce83741c35c3724 | Source revision present. No matching candidate executable in local dist or scratch. | Unavailable for this check | Skipped, no substitute |
| `target/release/tkt.exe` | 0.4.0 5cf6005 | Both present | Passed |
| `target/debug/tkt.exe` | Built from 5cf6005 | Unknown | Startup failure on --version and capabilities, stack overflow |

SHA-256 for installed and optimized executables respectively

- `D2CD25E0F1F177986B2353D974A7BC4DC67BAAAA38A5D5279C03760424EBC080`
- `D7091BB9C9BFA289277426D0ED318484972EA264ADF0519BA6312FCBCC7CA1E7`

Run `cargo build --locked --offline --release` for the local optimized build. Set TKT_FIXTURE_BINARY to each approved absolute executable path and run `node --test tools/workflow-fixtures.test.mjs`. The temporary repository compares file hashes before and after ready, query, validation and creation preview. Tests with no selected binary skip the CLI part. Catalog cases only check the expected options and workflow contract. Routing remains unmeasured.

The offline scorer follows [the alignment protocol](../agents/harness-alignment.md). A distinct receipt and fresh session are needed for each slot. An environment identifier represents the controlled settings and baseline excluding the named change. Missing proof cannot count as success. The synthetic ceilings are not spending authority.

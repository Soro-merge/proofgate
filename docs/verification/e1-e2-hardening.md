# Post-v1 hardening audit — E1 scanner fix and E2 release smoke step (2026-12-18)

Final local audit of post-v1 items E1 (doc-comment / bodyless-declaration scanner fix) and
E2 (macOS smoke test in the release workflow). Every command and output below was executed on
2026-12-18 in the working repo `C:\Users\Devine\Desktop\help oc\proofgate` (head `3c16e48` plus
the uncommitted E1/E2 changes). Nothing in this file is projected or invented; anything not run
is labelled as such.

This audit did **not** modify production code or `.github/workflows/release.yml`.

## Working-tree state under audit

`git status --short` before the audit:

```
 M .github/workflows/release.yml   <- E2: macOS-only smoke step before packaging
 M crates/guard/src/scan.rs        <- E1: bodyless-declaration handling + 4 regression tests
 M docs/FEATURE-GUIDE.md
 M docs/field-reports/real-scans.md
 M docs/judging-evidence.md
```

## Quality gates (all run for this audit)

| Gate | Command | Result |
| --- | --- | --- |
| Formatting | `cargo fmt --all -- --check` | exit 0, no output (clean) |
| Lints | `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 — `Finished \`dev\` profile [unoptimized + debuginfo] target(s) in 9.38s` |
| Tests | `cargo test --workspace` | exit 0 — **21 passed, 0 failed**: guard 16, guarded 2, registry 3 |
| Whitespace | `git diff --check` | exit 0, no whitespace errors (only informational `LF will be replaced by CRLF` conversion warnings) |
| Demo | `powershell -ExecutionPolicy Bypass -File scripts\demo.ps1` | exit 0 — all six stages correct (see below) |

Guard test binaries: `16 passed` in `crates/guard` including the four E1 regression tests
(`trait_method_declarations_do_not_require_an_opening_brace`,
`trait_declarations_skip_only_bodyless_methods`,
`doc_comment_examples_do_not_create_or_hide_functions`,
`nested_attributes_and_multiline_declarations_preserve_following_bodies`);
`2 passed` (guarded) and `3 passed` (registry) on the host toolchain. Total 21 = 16 CLI + 5 contract.

Demo stages (identical in both runs described below): stage 1 vulnerable pair exits **1** with
6 findings (`high=4 medium=2`, digest `05b442f7…`); stage 2 remediated pair exits **0**
(digest `1ae00576…`); stage 3 offline receipt written, wasm hash `69da5c21…`; stage 4 all seven
receipt fields `MATCH`; stage 5 tampered digest `000…000` produces `MISMATCH` and exit **1**;
stage 6 prints the recorded testnet IDs/txs. Final line `DEMO COMPLETE`.

## E1 — scanner fix, proven in both directions on the pinned OpenZeppelin source

Upstream source: `../research/stellar-contracts` (OpenZeppelin stellar-contracts), working tree
clean, at exactly the pinned commit `c7e9cc845ccffc21a4caf24fca02eb84727db66f`
(`git rev-parse HEAD`; `git status --short` empty). The scanned directory
`packages/contract-utils/src/upgradeable/` contains `mod.rs`, `storage.rs`, `test.rs`.

**Before the fix** — the binary that was in `bin\guard.exe` at audit start (SHA-256
`16baa5555a1491f384a4700ecd89b03615ecd665e6d3245949edaa09daffb66e`, built 2026-12-18 05:01
local, i.e. before the E1 edit to `scan.rs` at 20:57 local) reproduces the originally documented
limitation verbatim:

```
PS> .\bin\guard.exe scan --candidate ../research/stellar-contracts/packages/contract-utils/src/upgradeable --format json
guard: error: parsing mod.rs: while reading function `upgrade`: no opening brace found
exit code: 2
```

**After the fix** — `cargo build --release -p guard` (exit 0) with the E1 code; the rebuilt
binary (SHA-256 `bde8bbe8efd9c785d829b531510fa606fefbd022764cb92f2674edf0c81249ee`, same bytes as
`target\release\guard.exe`) scans the same pinned directory without any parse error:

```
PS> .\bin\guard.exe scan --candidate ../research/stellar-contracts/packages/contract-utils/src/upgradeable --format json
{
  "schema_version": "guard-report/1",
  "tool_version": "0.1.0",
  "findings": [
    {
      "id": "upgrade-unprotected-1",
      "rule": "upgrade-unprotected",
      "severity": "high",
      "file": "storage.rs",
      "line": 54,
      "function": "upgrade",
      "message": "`upgrade` swaps the contract wasm without any `require_auth` in its body; anyone could upgrade this contract"
    }
  ],
  "summary": { "high": 1, "medium": 0, "low": 0, "files_scanned": 3 },
  "verdict": "fail",
  "report_digest": "5ff7ce38e1f36e2f4a205491bf5910e7503a098d12ea823f282d1612be1a7808"
}
exit code: 1
```

`PS> .\bin\guard.exe --version` → `guard 0.1.0`.

**Reading of this result (important):**

- The E1 completion test — *"real OZ `mod.rs` no longer produces the documented false parse
  path"* — **passes**: the scan now completes parsing all 3 files; nothing aborts with
  `no opening brace found`.
- The one remaining finding is **not a parser issue and not new E1 breakage**: it is the
  scanner's pre-existing `upgrade-unprotected` rule flagging OZ's low-level helper
  `pub fn upgrade(e: &Env, new_wasm_hash: &BytesN<32>)` at `storage.rs:54`, whose body only
  calls `e.deployer().update_current_contract(...)`. OpenZeppelin's own doc-comment on that
  function says: *"**IMPORTANT**: This function lacks authorization checks and should only be
  used in admin functions that implement their own authorization logic."* The finding is a true
  statement about that helper; it was never visible before because the `mod.rs` parse error used
  to abort the scan before `storage.rs` was reached. Scanning a library helper directory
  (not a deployable contract) is expected to surface it.
- **Correction applied during this audit:** the previous draft of this section in
  `docs/field-reports/real-scans.md` recorded the directory command above with output
  `"findings": []`, `"files_scanned": 1`, `verdict: pass`. A genuine rerun of that exact command
  cannot produce that output (the directory has 3 files and yields the finding above), so the
  field report was corrected to the verbatim result shown here. Note the zero-finding report
  digest `1ae00576…` is shared by *every* zero-finding scan (the digest deliberately excludes
  paths and file contents), so a matching digest alone does not identify what was scanned.

## E2 — release workflow macOS smoke step: verified locally, not yet on a real runner

`.github/workflows/release.yml` (working tree) adds a step between build and packaging in the
`cli` matrix job:

- name `Smoke test guard binary (macOS)`, guarded by `if: ${{ startsWith(matrix.os, 'macos-') }}`,
  so it runs only on the `macos-15-intel` and `macos-15` jobs;
- asserts the built binary exists and is executable, runs `"$GUARD" --version`, then requires
  the remediated fixture pair to exit **0** and the vulnerable fixture pair to exit **1**
  before the packaging step runs.

Local verification performed in this audit:

1. **YAML parses.** PyYAML (`python -c "import yaml; yaml.safe_load(...)"`) loads the workflow;
   jobs are `cli`, `wasms`; the smoke step is present with the macOS-only condition.
2. **Smoke-step commands simulated locally** on Windows with the current-source binary
   (exact commands from the step):

   ```
   PS> .\bin\guard.exe --version
   guard 0.1.0
   PS> .\bin\guard.exe scan --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate --format json
   "findings": [], "files_scanned": 1, "verdict": "pass"   (exit code 0)
   PS> .\bin\guard.exe scan --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate --format json
   (exit code 1)
   ```

   All three behave exactly as the step asserts.
3. **actionlint:** the implementing worker ran `actionlint` on the workflow with no findings in
   the new step and two pre-existing `softprops/action-gh-release@v1` warnings (unrelated to E2).
   This audit could **not** independently re-run actionlint because the tool is not installed on
   this machine (`where.exe actionlint` finds nothing). The prior result therefore stands as
   reported, not re-verified here.

**Real CI confirmation:** the smoke step ran on real GitHub macOS runners as part of the
`release` workflow run 50485005415 on tag `v1.1.0-hardening` (push `event`). The `CLI (macos-x86_64)`
and `CLI (macos-aarch64)` jobs both completed **success**; since the smoke step sits between build
and packaging with `set -e`, its assertions (`--version`, remediated exit 0, vulnerable exit 1)
passed on both runners before packaging ran. The change is now proven on macOS Intel and Apple
Silicon, not just simulated locally.

## Binary provenance note (`bin\guard.exe`)

- At audit start `bin\guard.exe` (SHA-256 `16baa555…`, mtime 05:01 local) was a **pre-E1 local
  build** — proven by the parse-error reproduction above. It is *not* the downloaded
  `v1.0.0-hackathon` release asset (that asset's SHA-256 is `2901f7ce…` per
  `ci-and-release.md`; the downloaded copy had already been replaced by a later local build
  before this audit). `bin/` is gitignored; nothing tracked changed.
- During this audit the pre-E1 binary was preserved at
  `%TEMP%\opencode\guard-prefix-e1-stale.exe` (hash above) and `bin\guard.exe` was rebuilt from
  the current working tree (`bde8bbe8…`).
- `scripts\demo.ps1` was run twice: once with the pre-E1 binary and once with the current-source
  binary. Both exited 0 with byte-identical stage outputs and digests (no demo stage exercises
  doc-comment parsing, so this is the expected result; the E1 code paths are proven by the tests
  and the OZ A/B scans above).

## Status after this audit (updated with real CI results)

- **E1: DONE** — fix verified in both directions on the pinned real-world source, 4 regression
  tests, all quality gates green, demo green; the corrected real-scan evidence is in
  `docs/field-reports/real-scans.md`.
- **E2: DONE** — macOS smoke step executed on real GitHub runners (both `macos-15-intel` /
  `CLI (macos-x86_64)` and `macos-15` / `CLI (macos-aarch64)` jobs) in release workflow run
  **50485005415**; binary `--version`, remediated scan exit 0, vulnerable scan exit 1 all passed.
  No further verification needed.

## CI run IDs for this hardening release

| Workflow | Run ID | Event | Head SHA | Conclusion | Note |
|---|---|---|---|---|---|
| `ci` (main push) | 50485000285 | push (main) | ec68ba7b | success | fmt, clippy, tests green |
| `ci` (tag push) | 50485005425 | push (v1.1.0-hardening) | ec68ba7b | success | |
| `release` | 50485005415 | push (v1.1.0-hardening) | ec68ba7b | success | **macOS smoke step executed** |
| `Proofgate Demo` | 50485000314 | push (main) | ec68ba7b | success | expected fail/pass + offline receipt |

All runs complete green. The `v1.1.0-hardening` release is available at
https://github.com/Soro-merge/proofgate/releases/tag/v1.1.0-hardening with 12 assets (same
four CLI binaries, checksums, three wasms, SHA256SUMS.txt as v1.0.0-hackathon, built from the
hardened source).

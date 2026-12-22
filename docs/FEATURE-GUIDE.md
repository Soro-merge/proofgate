# Proofgate — Feature Guide

Full inventory of what actually ships, grouped by area. Verified against the
shipped build: `guard` **2.0.0** built from this repository, with real command
outputs recorded on **2026-12-22** (Windows; commands are cross-platform) —
see `docs/tour/onboarding.md` for the recorded transcripts. v1 evidence
(testnet, release assets, dashboards) was verified earlier and is preserved
where noted. v2 verification (CI, `Proofgate Demo`, the `v2.0.0` release, Pages
deploy and live checks) is recorded in `docs/verification/v2-policy-gate.md`. Anything
limited or unverified is marked here instead of being implied.

## 1. On-chain policy contracts (unchanged in v2)

| Feature | What it does | How to use it |
| --- | --- | --- |
| Attestation registry | Stores passing attestations per `(contract_id, wasm_hash, admin_id)`. Counts only distinct allowlisted attesters; 2-of-3 quorum required to pass. | Deployed on testnet at `CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX`. Inspect with `stellar contract invoke --id CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX --source-account <identity> --network testnet -- passing_count --contract_id CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F --wasm_hash 69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51 --admin_id GDJE3HMO2GU3SYDC6J2OOUWC22GPJN7JYYUOIIDVTPPWXK7YL3YTW7B5`. |
| Immutable allowlist | Registry v1 pins exactly three attester addresses at construction; no admin setter and no rotation. | Inspect `contracts/registry/src/lib.rs`; instantiate your own registry with three keys you choose. |
| Timelocked attester rotation (v2 crate) | `contracts/registry-timelock`: only current attesters can rotate; 2-of-3 approvals + constructor timelock (`rotation_delay_ledgers`); new sets exclude the guarded contract's admin; a rotated-out key's old receipts stop counting toward quorum. Same gate interface as v1, so the guarded contract is unchanged. | Live testnet proof with rotation delay 30: propose→approve→(apply before delay refused)→apply accepted; evidence `docs/verification/e4-attester-rotation-proof.md`, record `deployments/testnet-rotation-proof.json`. Production value 17280 in `deployments/presets/production.json`. |
| Self-attestation rejected | `attest()` asserts `attester != admin_id`, so the contract's own admin cannot satisfy a quorum for itself. | Attempting attestation with the admin key fails in simulation (`UnreachableCodeReached`); see `docs/evidence/testnet.md`. |
| Non-allowlisted attester rejected | Only the three pinned keys can attest. | Attempting attestation with any other key fails in simulation. |
| Review delay enforced | Registry returns the ledger where the quorum formed; the guarded contract refuses `upgrade()` until `current_ledger >= quorum_ledger + delay`. | Spike deployment returns `1`. Production preset (`deployments/presets/production.json`) sets `17280` ledgers (~24h); a live testnet proof with `60` ledgers showed upgrade refused before, accepted after: `docs/verification/e3-testnet-delay-proof.md`, deployment `CALBINRGMOEVMCULS375X7UUD5MLYG44SPH5CWR7ZX7OVHJEW262QIQW` (`delay_ledgers()` = `60`, now version `2`). |
| Deployment presets | Constructor-input presets for new deployments (no code change needed to change the review window). | `deployments/presets/production.json` (mainnet configuration, not deployed) and `deployments/presets/README.md`; live testnet record `deployments/testnet-delay-proof.json`. |
| Guarded upgrade gate | `upgrade()` requires admin auth, asks the registry `upgrade_allowed()`, and only then calls `update_current_contract`. | Deployed on testnet at `CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F` (now version `2`). |
| Candidate v2 artifact | Second contract wasm used for the blocked/allowed upgrade demonstration; its hash is the attested artifact. | Wasm is committed at `contracts/prebuilt/candidate.wasm`; SHA-256 `69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51`. |

Limits: registry v1's allowlist stays immutable (rotation exists only in the v2
`registry-timelock` crate); the submitted spike deployment keeps its 1-ledger
delay (a production preset and live 60-ledger testnet proof exist — see
section 1). Both are documented, not hidden. v2.0 changes **no** contract code
and **no** prebuilt wasm.

## 2. `guard` CLI — global

| Feature | What it does | How to use it |
| --- | --- | --- |
| Version | Prints `guard <version>`; the shipped build is `2.0.0`. | `guard --version` → `guard 2.0.0` (exit `0`). |
| Exit codes | `0` pass/verified, `1` findings or mismatch (including policy `fail` and wasm-diff `fail`), `2` usage, IO, parse or invalid-config error. Errors print `guard: error: <message>` on stderr, never a panic. | Script against them; the CI smoke checks and the demo assert them. |
| Subcommands | `scan`, `policy check`, `attest`, `verify`, `wasm inspect`, `wasm diff`. | `guard --help` lists them. |

Report digests bind `tool_version`: a 2.0.0 scan digest differs from the same
scan under a 1.x binary, and v1 receipts verify with a v1 binary, not v2.
Intended and documented (`docs/design/v2-policy-gate.md` §1).

## 3. `guard scan`

```
guard scan --candidate <dir> [--baseline <dir>] [--out <report.json>]
           [--format text|json|sarif] [--sarif-out <report.sarif>]
```

| Feature | What it does | How to use it |
| --- | --- | --- |
| `--candidate` (required) | The tree being upgraded to. Must be a directory containing `.rs` files. | `guard scan --candidate fixtures/vulnerable/candidate`. |
| `--baseline` (optional) | When given, diff rules run; without it only candidate-only checks (unprotected upgrade) run. | Compare two fixture trees as above. |
| `--format` | stdout format: `text` (default), `json`, or `sarif`. Unknown values are a usage error (exit `2`). | `--format json` prints the `guard-report/1` document. |
| `--out` | Always writes the JSON report (`guard-report/1`), independent of `--format`; prints `report written to <path>` on stderr. | `--out report.json`. |
| `--sarif-out` | Writes the SARIF 2.1.0 document to a file (rendered whenever `--format sarif` or `--sarif-out` is set); prints `sarif written to <path>` on stderr. | `--format sarif --sarif-out report.sarif`. |
| Report digest | Findings sorted by `(rule, file, line, id)`; no timestamps or absolute paths; `report_digest` is a SHA-256 over the canonical report, stable across repeated runs of the same tool version. | Recorded 2026-12-22: vulnerable pair `d14d520d19f149fa9b8fc8511eb1d9416fec38feecf331bb200b37e5272894d2` (exit `1`), remediated pair `bc300c4e2289f82bbf7192c3468c99bb08d2cffd8d3b8f30fbbaeac7b531fec2` (exit `0`). |
| Verdict | `fail` when any high-severity finding exists, else `pass` (scan-level; the policy gate applies its own threshold). | First text line: `guard 2.0.0 | 1 file(s) | high=4 medium=2 low=0 | verdict=fail`. |

### Rule catalogue (9 rules, exact default severities)

Descriptions and default severities come from the SARIF rule metadata
(`crates/guard/src/sarif.rs`); detection logic is in `crates/guard/src/scan.rs`.
Order below is the SARIF catalogue order (index = `ruleIndex`).

| # | Rule id | Default severity | What it detects |
| --- | --- | --- | --- |
| 0 | `upgrade-unprotected` | high | `update_current_contract` is called inside a function body that contains no `require_auth`; anyone could replace the contract wasm. |
| 1 | `auth-removed` | high | A public entry point required `require_auth` in the baseline and no longer does. |
| 2 | `auth-added` *(v2)* | medium | A public entry point did not require `require_auth` in the baseline and now does; callers that do not sign will fail. |
| 3 | `storage-key-drift` | high | `DataKey` variants were removed, reordered or inserted mid-list, so stored discriminants no longer line up. |
| 4 | `storage-key-type-changed` *(v2)* | high | A `DataKey` variant present in both trees changed its payload shape or type (e.g. `Foo` → `Foo(u64)`, `Foo(u64)` → `Foo(u32)`, tuple → struct); stored values may no longer decode. |
| 5 | `entrypoint-removed` | medium | A public entry point present in the baseline was removed, or its file was deleted, breaking existing callers. `__constructor` is excluded. |
| 6 | `entrypoint-visibility-changed` *(v2)* | medium | A public entry point exists in the candidate but is no longer `pub`. |
| 7 | `entrypoint-signature-changed` | medium | A public entry point parameter count changed between the baseline and the candidate. |
| 8 | `enum-variant-drift` | medium | A non-`DataKey` enum had variants removed, reordered or inserted mid-list. |

Deliberately compatible (never flagged): new entry points, and enum variants
appended at the end. Variant payload normalisation strips attributes/comments,
removes whitespace and the trailing comma; enum body splitting respects nested
`<>`, `()`, `{}`. Existing v1 fixture outputs are unchanged: the vulnerable
pair still yields exactly the same 6 findings (4 high, 2 medium).

Malformed input handling: parser errors return `guard: error: ...`, exit `2`,
no panic (e.g. `fixtures/malformed`; reproduced in
`docs/verification/sabotage-windows.md` and unit tests).

## 4. SARIF 2.1.0 output

| Feature | What it does | How to use it |
| --- | --- | --- |
| Document shape | `"$schema": "https://json.schemastore.org/sarif-2.1.0.json"`, `"version": "2.1.0"`, one run with `tool.driver` (`name: "Proofgate guard"`, `version: <tool version>`, `informationUri: https://github.com/Soro-merge/proofgate`) and `automationDetails.id: "guard-scan/"`. | `guard scan … --format sarif` (printed) or `--sarif-out <file>` (written). Recorded 2026-12-22 on the vulnerable pair: 9 rules, 6 results, exit `1`. |
| Rule metadata | All 9 rule ids in catalogue order, each with `id`, `name`, `shortDescription`, `fullDescription`, `helpUri` (this guide), `defaultConfiguration.level` and `properties.tags: ["security", "soroban-upgrade"]`. | Visible in the document; asserted by `crates/guard/src/sarif.rs` tests and the CI smoke check (`rules|length == 9`). |
| Results | `ruleId`, `ruleIndex` (index into the rules array), `level`, `message.text`, `locations[0].physicalLocation` (`artifactLocation.uri` relative path + `region.startLine`), `partialFingerprints["proofgateFindingId/v1"]`, `properties` (`findingId`, `severity`, `function` omitted when absent). | Recorded result order on the vulnerable pair: `auth-removed-1` (idx 1, error), `auth-removed-2` (idx 1, error), `entrypoint-removed-1` (idx 5, warning), `entrypoint-signature-changed-1` (idx 7, warning), `storage-key-drift-1` (idx 3, error), `upgrade-unprotected-1` (idx 0, error). |
| Severity mapping | `high` → `error`, `medium` → `warning`, `low` → `note`. | `level_for()` in `crates/guard/src/sarif.rs`; unit-tested. |
| Sorting & determinism | Results sorted by `(rule, file, line, id)`; no timestamps, no absolute paths, no machine-specific data; repeated runs produce identical bytes. | Unit tests in `crates/guard/src/sarif.rs`; `scripts/build-site.py` re-checks structure on every dashboard build. |
| Not auto-uploaded | The composite action produces `report.sarif` but does **not** upload it to GitHub code scanning. Wiring `github/codeql-action/upload-sarif` is left to the caller (design doc §7). | In your workflow: `uses: github/codeql-action/upload-sarif` with the action's `sarif-path` output. |

## 5. `guard policy check` (v2)

```
guard policy check --config <proofgate.json> --candidate <dir> [--baseline <dir>]
                   [--baseline-wasm <a.wasm> --candidate-wasm <b.wasm>]
                   [--format text|json] [--out <policy-report.json>]
                   [--today YYYY-MM-DD]
```

| Feature | What it does | How to use it |
| --- | --- | --- |
| `--config` (required) | Path to a `proofgate-policy/1` JSON config. | `--config examples/policy/strict.json`. |
| `--candidate` (required) / `--baseline` (optional) | Source trees, same semantics as `guard scan`. | As in the scan step. |
| `--baseline-wasm` / `--candidate-wasm` | Optional wasm interface gate; **must be given together** (one side alone → exit `2`). Runs `wasm::diff`; changes with severity ≥ `wasm.fail_on` fail the gate. | `--baseline-wasm contracts/prebuilt/guarded.wasm --candidate-wasm contracts/prebuilt/candidate.wasm`. |
| `--format` | `text` (default) or `json`. Unknown → exit `2`. | Text ends with `policy_digest: <hex>` and `verdict: pass|fail`. |
| `--out` | Always writes the JSON policy report regardless of `--format`; prints `policy report written to <path>` on stderr. | `--out policy-report.json`. |
| `--today` | Evaluation date used **only** for waiver expiry; must be a real calendar date `YYYY-MM-DD`; default is the current UTC date. | `--today 2026-12-22` for reproducible CI/dashboard runs. |
| Exit codes | `0` pass, `1` fail, `2` usage/IO/config error. | Recorded 2026-12-22: strict on vulnerable `1`, strict on remediated + wasm `0`, waiver demo `1`. |

### Policy config — `proofgate-policy/1`

Reference: `examples/policy/strict.json` and `examples/policy/waiver-demo.json`.

| Field | Required | Default | Meaning |
| --- | --- | --- | --- |
| `schema_version` | yes | — | Must be exactly `proofgate-policy/1`. |
| `fail_on` | no | `high` | Finding threshold: `low`, `medium` or `high`. |
| `rules` | no | `{}` | Map of rule id → `off`, `low`, `medium` or `high`. Keys must be one of the 9 rule ids. `off` moves findings to `ignored`; a severity replaces the finding's severity (finding `id` unchanged). |
| `wasm.fail_on` | no | `high` | Wasm change threshold when the wasm gate is used. |
| `waivers[]` | no | `[]` | Each entry requires `rule` (known rule id), `file` (relative path as printed by the scanner) and `reason` (non-empty string); optional `function` (string), `line` (positive integer), `expires` (`YYYY-MM-DD` real calendar date). |

Unknown fields are rejected at every level (`deny_unknown_fields`). Validation
errors → exit `2` with a clear message, never a panic: bad schema version, bad
`fail_on`, unknown rule id, invalid severity, empty `reason`/`file`, `line: 0`,
invalid `expires`, unpaired wasm paths, invalid `--today`. Config files must be
UTF-8 **without BOM** (a BOM fails JSON parsing with exit `2` — recorded
2026-12-22; watch out for Windows editors that add one).

Evaluation order:

1. Run `scan::scan(baseline, candidate)` → raw report.
2. Apply `rules`: `off` → `scan.ignored` (reason `rule disabled by policy`);
   severity value → replaces the finding's severity.
3. Apply `waivers` in list order to the remaining findings. A waiver matches
   when `rule` and `file` equal the finding's and, if present, `function`/`line`
   equal. `expires < evaluated_on` (string comparison of `YYYY-MM-DD`) is
   **expired** and never matches. The first matching active waiver moves the
   finding to `scan.waived` with `waiver_index`, `reason`, `expires`. Waivers
   that matched nothing → `unused_waivers`; expired ones → `expired_waivers`.
4. If both wasm paths are given, run `wasm::diff`; changes ≥ `wasm.fail_on` fail.
5. Verdict `fail` if any effective finding has severity ≥ `fail_on`, or the
   wasm gate fails; otherwise `pass`.

### Policy report — `proofgate-policy-report/1`

| Field | Meaning |
| --- | --- |
| `schema_version`, `tool_version`, `policy_schema_version` | Always `proofgate-policy-report/1`, the CLI version (`2.0.0`), `proofgate-policy/1`. |
| `evaluated_on` | The date used for waiver expiry (`--today` or current UTC). |
| `policy_digest` | SHA-256 of canonical JSON over `schema_version`, `tool_version`, `policy_schema_version`, `fail_on`, `wasm_fail_on`, effective `findings`, `waived`, `ignored`, `wasm`, `verdict`. **Excludes `evaluated_on`**: the same outcome digests identically on any day; expiring a waiver changes the outcome and therefore the digest. Recorded 2026-12-22: strict/vulnerable `ef17f7e1…7d0`, strict/remediated+wasm `beb200d0…d00`, waiver-demo (active) `b95752cd…7ff`, waiver-demo (expired, same outcome as strict) `ef17f7e1…7d0`. |
| `verdict`, `fail_on`, `wasm_fail_on` | `pass`/`fail` and the effective thresholds. |
| `counts` | `high`, `medium`, `low` (effective findings), `waived`, `ignored`, `wasm_high`, `wasm_medium`, `wasm_low`. |
| `scan` | `report_digest` (raw scan report digest), `scan_verdict` (raw scan verdict), `findings` (effective, sorted), `waived[]` (`finding`, `waiver_index`, `reason`, `expires` or null), `ignored[]` (`finding`, `reason`). Sorted by `(rule, file, line, id)`. |
| `wasm` | `null`, or the full `wasm::diff` JSON (`schema_version`, `tool_version`, `baseline_sha256`, `candidate_sha256`, `changes`, `verdict`). |
| `unused_waivers[]`, `expired_waivers[]` | `waiver_index`, `rule`, `file`, `expires` (or null). |
| `failures[]` | Human-readable strings, empty on pass, e.g. `"6 finding(s) at or above fail_on=medium"`, `"2 wasm change(s) at or above wasm fail_on=high"`. |

Recorded text output (2026-12-22, waiver demo, `--today 2026-12-22`):
`counts: high=3 medium=2 low=0 waived=1 ignored=0 …`, one `waived:` line with
reason and expiry, `failures: - 5 finding(s) at or above fail_on=medium`,
`verdict: fail`, exit `1`. With `--today 2028-01-01` the waiver expires:
`expired_waiver: #0 upgrade-unprotected src/lib.rs (expired 2027-12-31)`,
6 effective findings, same digest as the strict policy.

Limits: waivers are a local/CI policy feature; there is no on-chain waiver
enforcement (the registry still enforces quorum + delay on whatever receipt is
submitted). `--today` affects only waiver expiry; it is excluded from the
digest by design.

## 6. `guard attest` / `guard verify`

| Feature | What it does | How to use it |
| --- | --- | --- |
| `guard attest` | Scans source, hashes the wasm, writes a receipt JSON. Offline by default. | `guard attest --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate --wasm contracts/prebuilt/candidate.wasm --contract-id <C…> --admin-id <G…> --attester <alias> --registry <C…> [--out out/receipt.json]`. |
| Receipt schema | `schema_version`, `network`, `registry`, `contract_id`, `admin_id`, `wasm_hash`, `report_digest`, `tool_binary_hash`, `tool_version`, `severity_counts {high, medium, low}`, `verdict`, `invoke_command` (the exact stellar CLI command that publishes it). | Recorded 2026-12-22: `wasm_hash: 69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51`, `tool_version: 2.0.0`, exit `0`, `(offline: not broadcast; re-run with --broadcast to publish)`. |
| Live broadcast | `--broadcast` resolves the attester alias through the Stellar CLI (`stellar keys address`) and invokes `attest` on the registry. | Add `--broadcast`. Requires Stellar CLI on PATH and a configured identity. One real broadcast is recorded: tx `1a0133b1d3b10f5a2c37560298b9785e6ae5fae9ac9b02e9bb18e1c28e6d0d6e`. |
| `guard verify` | Recomputes scan digest, wasm SHA-256, verdict, severity counts and tool version from current source + wasm and compares every field to the receipt. Fails on any mismatch. | `guard verify --receipt out/receipt.json --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate --wasm contracts/prebuilt/candidate.wasm` → seven `MATCH` lines + `VERIFIED: every field in the receipt recomputes from the current source and wasm`, exit `0` (recorded 2026-12-22). Tampered digest → `MISMATCH report_digest`, exit `1`. |
| Defaults | `--network testnet`, `--out out/receipt.json`. | Override with flags. |

## 7. `guard wasm inspect` / `guard wasm diff`

| Feature | What it does | How to use it |
| --- | --- | --- |
| `guard wasm inspect` | Decodes the compiled wasm's `contractspecv0` (exported functions, public structs/unions/enums/error enums/events, docs) and `contractmetav0`/`contractenvmetav0` metadata. Also lists heuristic `storage_key_candidates` (names only, from pooled data-section literals — not a layout). `--format text|json` (default text); unknown format → exit `2`; `--out <file>` also writes the JSON record. | Recorded 2026-12-22: `guard wasm inspect fixtures/wasm-spec-probe/probe.wasm` → `sha256=c6555c01…7bfb`, 2763 bytes, 5 functions, struct `Record`, union `Choice`, enum `Mode`, error enum `Fail`, event `Transfer`, exit `0`. |
| `guard wasm diff` | Compares the exported interface of two compiled wasms (doc strings and `__constructor` changes ignored). High (`fail`, exit `1`): `wasm-entrypoint-removed`, `wasm-entrypoint-signature-changed`, `wasm-type-removed`, `wasm-type-changed`, `wasm-event-removed`, `wasm-event-changed`. Low (compatible): added entry points/types/events, and `wasm-type-extended` (enum case appended at the end). `--format text|json` (default text); unknown format → exit `2`; `--out <file>` writes the JSON record. | Recorded 2026-12-22: `registry.wasm` → `registry-timelock.wasm` = `verdict=pass | changes=7` (six low additions + `RotationRequest`), exit `0`; reverse = `fail`, 7 high, exit `1`; `guarded.wasm` → `candidate.wasm` = `pass`, 0 changes (doc-only). |
| Limitation | Public-interface only. Storage layouts are **not** recovered: the storage-key enum is not in the spec, discriminants/value types are erased, data-section strings are pooled without boundaries (`docs/research/wasm-storage-layout.md`). | Stated on every wasm bundle in the dashboard too. |

## 8. GitHub composite action v2 (`.github/actions/proofgate`)

The action scans, always writes SARIF, and — when given a policy `config` —
runs the policy gate and enforces its verdict.

### Inputs

| Input | Required | Default | Meaning |
| --- | --- | --- | --- |
| `path` | yes | `.` | Baseline source directory. |
| `candidate-path` | yes | — | Candidate source directory. |
| `wasm` | no | `""` | Candidate wasm (attestation set). |
| `contract-id` | no | `""` | Guarded contract ID (attestation set). |
| `admin-id` | no | `""` | Guarded contract admin (attestation set). |
| `attester` | no | `""` | Stellar CLI identity alias (attestation set). |
| `registry` | no | `""` | Registry contract ID (attestation set). |
| `network` | no | `testnet` | Network recorded in the receipt. |
| `binary` | no | `""` | Local guard binary; when empty the action downloads `guard-linux-x86_64` + `.sha256` from the `version` release and verifies with `sha256sum -c` (Linux only for the download path). |
| `version` | no | `latest` | Release tag to download when no binary is provided. |
| `artifact-name` | no | `proofgate-report` | Prefix for uploaded artifacts. |
| `config` *(v2)* | no | `""` | Path to a `proofgate-policy/1` JSON; enables the policy gate. |
| `baseline-wasm` *(v2)* | no | `""` | Baseline wasm for the policy wasm gate; requires `candidate-wasm`. |
| `candidate-wasm` *(v2)* | no | `""` | Candidate wasm for the policy wasm gate; requires `baseline-wasm`. |

### Outputs

| Output | Meaning |
| --- | --- |
| `verdict` | Scan verdict (`pass`/`fail`). |
| `report-path` | Path to `report.json`. |
| `report-digest` | Deterministic scan report digest. |
| `exit-code` | `guard scan` exit code (0/1). |
| `receipt-path` | Path to the attestation receipt (empty without the five attestation inputs). |
| `sarif-path` *(v2)* | Path to `report.sarif` (always produced). |
| `policy-verdict` *(v2)* | Policy verdict (empty without `config`). |
| `policy-digest` *(v2)* | Policy report digest (empty without `config`). |
| `policy-report-path` *(v2)* | Path to `policy-report.json` (empty without `config`). |
| `policy-exit-code` *(v2)* | `guard policy check` exit code (empty without `config`). |

### Behaviour

| Feature | What it does |
| --- | --- |
| Scan step | Runs `guard scan --out report.json --format json`; fails with exit `2` on an empty report or an unexpected exit code. |
| SARIF step *(v2)* | Always runs `guard scan --format sarif --sarif-out report.sarif`; fails on empty SARIF or unexpected exit code. |
| Annotations | Emits GitHub annotations per finding: high → `::error`, medium → `::warning`, low → `::notice`, with file and line. |
| Attestation | When all five attestation inputs are set, builds an **offline** receipt (`receipt.json`), exposes `receipt-path`, uploads `<artifact-name>-receipt`. The action never broadcasts. |
| Policy gate *(v2)* | When `config` is set, runs `guard policy check --config … --format json --out policy-report.json` (with the wasm pair when both wasm inputs are set); passing only one wasm input fails with `::error` and exit `2`. Prints `.failures[]` and records the policy outputs. |
| Artifacts | `<artifact-name>`: `report.json` + `report.sarif` (30-day retention); `<artifact-name>-receipt`: `receipt.json`; `<artifact-name>-policy`: `policy-report.json`. All uploaded `always()` when produced. |
| Enforcement | Final steps exit `1` when the scan exit code is not `0` or the policy exit code is not `0`, with `::error` messages pointing at the artifacts. |

Limits: the action shell steps use bash and `jq` (present on GitHub-hosted
Ubuntu runners); Windows/macOS runners are not supported by the action wrapper.
The action does not broadcast on-chain and does not upload SARIF to GitHub code
scanning (caller's job). **Live-run verification of the v2 action on
GitHub-hosted runners:** `Proofgate Demo` run 51153462968 (attempt 2, all 8 jobs
passed); evidence in `docs/verification/v2-policy-gate.md`. The v1 action behaviour (scan, receipt,
annotations, enforcement) was verified in `Proofgate Demo` runs — see
`docs/verification/ci-and-release.md`.

## 9. CI, release and Pages workflows

| Workflow | What it does |
| --- | --- |
| `ci.yml` | On push/PR: `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace`, installs pinned Stellar CLI 30.1.0 (prebuilt, SHA-256 checked), builds all four contracts (registry, registry-timelock, guarded, candidate), builds the CLI, runs **policy gate and SARIF smoke checks** (strict/vulnerable → exit 1, verdict `fail`, 6 findings; strict/remediated + wasm → exit 0, pass, 0 findings, wasm pass 0 changes; waiver-demo → exit 1, 1 waived, 5 findings; SARIF on vulnerable → version 2.1.0, 9 rules, 6 results), builds the dashboard site (`build-site.py`, which itself asserts every bundle), runs the offline demo twice (prebuilt binary + clean `cargo run` fallback), and syntax-checks the blocked-upgrade reproducer. |
| `proofgate-demo.yml` | On push/PR to `main`: expected-fail consumer check (`examples/consumer` vs `fixed`, exit 1), expected-pass check (exit 0), and six composite-action jobs: local pass, local fail (`continue-on-error`), offline attestation, downloaded release binary, **policy pass + SARIF** (asserts `policy-verdict`/`policy-exit-code`/`policy-digest`/`sarif-path` and artifact contents), **policy fail** (remediated source pair + breaking wasm diff `registry-timelock.wasm` → `registry.wasm`: scan passes, so only the policy gate fails the action; asserts action failure, `policy-verdict=fail`, `policy-exit-code=1`, 0 scan findings, wasm `fail` with 7 changes, 0 SARIF results). |
| `release.yml` | On `v*` tags: builds Linux x86_64, macOS Intel (`macos-15-intel`), macOS Apple Silicon (`macos-15`), Windows x86_64 CLI binaries with `.sha256` files; macOS jobs smoke-test the binary (`--version`, remediated scan exit 0, vulnerable scan exit 1); a `wasms` job packages the three prebuilt wasms + `SHA256SUMS.txt`. `v1.0.0-hackathon` and `v2.0.0` each produced 12 assets (verified; `v2.0.0` from run 51153877528 and currently `latest`). |
| `pages.yml` | On push to `main` touching `site/**`, `scripts/build-site.py`, `fixtures/**`, `contracts/prebuilt/**`, `examples/policy/**` or the workflow itself (plus manual dispatch): builds the CLI, runs `build-site.py` with `GITHUB_SHA`, deploys `public/` to GitHub Pages. This is how the live dashboard gets v2 content — after merge to `main`. |

## 10. Read-only hosted dashboard v2

Static GitHub Pages site at https://soro-merge.github.io/proofgate/ — generated
by `scripts/build-site.py` from real `guard` runs, deployed by `pages.yml` from
`main`. The live URL serves v2 content after the 2026-12-22 Pages deploy (run
51153463211: schema `proofgate-dashboard/2`, tool `2.0.0`, 10 bundles). No backend, no
write endpoints, no wallet, no transactions; CSP `default-src 'self';
img-src 'self' data:`; no inline scripts. All frontend behaviours below were
verified against `site/index.html` and `site/app.js` in this repository on
2026-12-22 and on the live v2 deploy (verification in `docs/verification/v2-policy-gate.md`).

| Feature | What it does | How to use it |
| --- | --- | --- |
| Manifest | `proofgate-dashboard/2`: `tool_version`, `guard_binary_sha256`, `source_commit`, `bundles[]` (id, title, kind, summary, notes, commands, artifacts with role/label/path/sha256/bytes, results with exit codes). | `public/data/manifest.json` after a build; recorded 2026-12-22: schema `proofgate-dashboard/2`, tool `2.0.0`, 10 bundles. |
| 10 bundles | `vulnerable-fixture` (scan, exit 1), `remediated-fixture` (scan, exit 0), `remediated-attestation` (offline attest + verify, 0/0), `tampered-receipt` (verify-mismatch, exit 1), `wasm-registry-upgrade` (diff, pass, 7 low), `wasm-guarded-doc-only` (diff, pass, 0), `wasm-registry-downgrade` (diff, fail, 7 high), `policy-strict-vulnerable` (policy, fail, 6 findings), `policy-remediated-pass` (policy + wasm gate, pass, 0/0), `policy-waiver-demo` (policy, fail, 1 waived + 5 findings). Scan bundles also carry `report.sarif`. | Browse cards or hash links, e.g. `#/policy-strict-vulnerable`. |
| Home: search | Search box matches title, id and summary (case-insensitive substring). | Type in "Search bundles" (placeholder "Title, id, or summary"). |
| Home: kind filter + sort | Kind dropdown (All kinds + the five kinds); sort: Default order / Title A–Z / Kind. | Dropdowns in the filter toolbar. |
| Home: live count, empty state, clear | "Showing N of M bundles" updates as you filter (`role=status`); "No bundles match these filters." empty state; "Clear filters" button resets and refocuses search. | Visible on the home view. |
| Home: rule reference | Collapsible "Rule reference" table: all 9 rules with default-severity badges and one-line descriptions (static `RULE_CATALOGUE` array at the top of `site/app.js`, in SARIF catalogue order). | Expand the `<details>` element on the home view. |
| Bundle cards | Cards show kind, title, summary and an asynchronously hydrated verdict loaded from each bundle's artifacts; verdict load failures surface as an alert banner. | Click a card or open its hash route. |
| Detail: commands + copy | Reproducible commands per bundle, each with a Copy button ("Copy" → "Copied"/"Copy failed", with a clipboard fallback). | Click Copy next to a command. |
| Detail: artifacts | Artifact list with human role labels, including `SARIF 2.1.0`, `Policy report (JSON)`, `Policy config (JSON)`, plus report/receipt/verify/diff labels; each artifact shows sha256 and size from the manifest. | Open a bundle and scroll to artifacts. |
| Detail: scan view | Verdict, severity stats, findings table, report digest, SARIF artifact. | `#/vulnerable-fixture`. |
| Detail: attestation / verify-mismatch views | Receipt fields (wasm hash, report digest, tool binary hash, severity counts), verification log; the tampered bundle shows the rejection. | `#/remediated-attestation`, `#/tampered-receipt`. |
| Detail: wasm-diff view | Verdict bar, baseline/candidate hashes, changes table with severity badges. | `#/wasm-registry-downgrade`. |
| Detail: policy view | Verdict bar, policy digest + raw scan report digest; stat tiles: Fail on, Wasm fail on, Evaluated on, High/Medium/Low, Waived, Ignored, Wasm changes (when evaluated); "Why it failed" callout listing `failures`; "Effective findings" table; "Waived findings" table (Rule/ID, Severity, Location, Function, Reason, Expires — "no expiry" when null); "Ignored findings" table; "Expired waivers"/"Unused waivers" subsections; "Wasm interface diff" subsection when the wasm gate ran. | `#/policy-strict-vulnerable`, `#/policy-remediated-pass`, `#/policy-waiver-demo`. |
| Routing | Hash routing (`#/…`, `hashchange` listener), "Report not found" page for unknown ids, error page when the manifest cannot load. | Edit the URL hash. |
| Generator | `scripts/build-site.py` runs the real CLI and asserts every expected exit code, verdict, count, SARIF structure (version, driver version, rule ids, results count) and policy outcome; `TODAY = "2026-12-22"` is passed as `--today` so policy artifacts are reproducible; stdout JSON is compared against the `--out` artifact. `/public` is generated at build time and gitignored. | `python scripts/build-site.py --guard target/release/guard --out public`; `ci.yml` and `pages.yml` run it. Recorded 2026-12-22: `build-site: wrote 10 bundles`, exit `0`. |

## 11. Policy reference and examples

| File | What it is |
| --- | --- |
| `examples/policy/strict.json` | Reference policy: `fail_on: "medium"`, `wasm.fail_on: "high"`, no overrides or waivers. Used by the strict bundles and CI smoke checks. |
| `examples/policy/waiver-demo.json` | Waiver demo: `fail_on: "medium"` plus one waiver for `upgrade-unprotected` / `src/lib.rs` / function `upgrade`, reason "Demo waiver: shows an explicit, auditable suppression; the other five hazards still fail the gate", `expires: "2027-12-31"`. |

## 12. Repo scripts and docs

| Feature | What it does | How to use it |
| --- | --- | --- |
| Offline replay demo | Six stages: vulnerable scan (fail), remediated scan (pass), offline receipt, recompute verification, tampered-receipt rejection, testnet evidence. Uses `bin/guard` / `bin\guard.exe` if present, else `cargo run -p guard`. | `bash scripts/demo.sh` or `powershell -ExecutionPolicy Bypass -File scripts/demo.ps1`; `--live` / `-Live` broadcasts a fresh attestation (needs Stellar CLI + `guard-attester3`). |
| Real-output clip | MP4/GIF rendered from the actual Windows clean-clone terminal log; narrated 92 s demo from real recorded outputs (synthetic TTS; not a live screen capture). | `docs/media/proofgate-demo.mp4`, `.gif`, `proofgate-demo-narrated.mp4`, notes in `proofgate-demo-narration.md`. |
| Blocked-upgrade reproducer | Calls guarded `upgrade` with an unattested wasm hash; simulation rejects it; read-only. | `bash scripts/reproduce-blocked-upgrade.sh` / `.ps1`. |
| Dashboard generator | See section 10. | `python scripts/build-site.py`. |
| Docs | Feature guide (this file), guided tour (`docs/tour/onboarding.md`), dashboard tour (`docs/tour/dashboard-onboarding.html`), v2 design contract (`docs/design/v2-policy-gate.md`), changelog (`CHANGELOG.md`), contributing (`CONTRIBUTING.md`), extending (`docs/EXTENDING.md`). | Linked from the README. |

## 13. Evidence and documentation

| Feature | What it does | How to use it |
| --- | --- | --- |
| Live testnet evidence | Real contract IDs, deploy/attestation/upgrade tx hashes, blocked/forged simulation failures, re-run commands. | `docs/evidence/testnet.md`, `deployments/testnet.json`. |
| Real field scans | Verbatim outputs for SDF upgradeable example (PASS), OpenZeppelin lazy-v1 (PASS), OpenZeppelin lazy-v1→v2 (one real medium finding), and our vulnerable control (6 findings). | `docs/field-reports/real-scans.md`, `oz-lazy-v1-to-v2.json`. |
| Verification logs | Windows clean-clone demo, Git Bash demo, sabotage/malformed checks, CI/release evidence, hardening (E1/E2), delay proof (E3), rotation proof (E4), dashboard (E6). | `docs/verification/`; v2 verification (`docs/verification/v2-policy-gate.md`) is recorded by the lead once CI/release runs complete. |
| Judging evidence map | Maps every claim to a command/file/URL and marks partial items honestly. | `docs/judging-evidence.md`. |
| Submission draft | Pre-filled DoraHacks text with verified tag/repo links and unchecked items. | `docs/submission.md`. |
| Guided tour | Numbered command-by-command walkthrough with expected output recorded from guard 2.0.0. | `docs/tour/onboarding.md`. |

## 14. Defaults, limits and things that do not exist

- Defaults: scan format `text`; policy format `text`, `--today` = current UTC
  date; attest output `out/receipt.json`, network `testnet`; action artifact
  `proofgate-report` (plus `-receipt` and `-policy`), version `latest`,
  artifact retention 30 days; dashboard `TODAY = 2026-12-22`.
- Disabled/conditional: composite attestation steps are skipped unless all
  five attestation inputs are supplied; policy steps and policy artifacts are
  skipped unless `config` is set; `--live` demo exits early without Stellar
  CLI; macOS/Windows runners are not supported by the composite action.
- Not implemented (design doc §7, explicitly not claimed): wasm
  storage-layout recovery (public interface extraction/diffing exists via
  `guard wasm inspect`/`diff`; internal storage layout is not recoverable from
  wasm — `docs/research/wasm-storage-layout.md`); mainnet deployment; a hosted
  write service or attestation backend; on-chain policy enforcement of waivers
  (waivers are local/CI only); automatic SARIF upload to GitHub code scanning
  inside the composite action; ZK proofs; GitHub Marketplace listing;
  on-chain broadcast from the GitHub Action; human-recorded screen capture
  (the TTS narrated demo remains as recorded).
- Rotation authority equals quorum authority (2-of-3): the timelock registry
  does not survive a two-key compromise — stated in the design doc, not hidden.
- Not verified by execution on this machine: macOS binaries were built on
  native runner labels and their Mach-O CPU types were checked (`x86_64` vs
  `arm64`), but the binaries were not executed on macOS hardware here.
- Verified by real runs on 2026-12-22 (details in
  `docs/verification/v2-policy-gate.md`): local 52 tests, `ci` runs 51153462948
  and 51153877464, `Proofgate Demo` run 51153462968 attempt 2, `release` run
  51153877528 (`v2.0.0`, 12 assets), `Proofgate Dashboard` run 51153463211 and
  the live v2 site/browser/tour checks. No human screen recording was made for
  v2.
- Submitted: DoraHacks Build https://dorahacks.io/build/55387 is under review;
  submission verification is in `docs/verification/dorahacks-submission.md`.
- Recorded: an optional narrated 92.1-second demo
  (`docs/media/proofgate-demo-narrated.mp4`) built from real recorded outputs
  with synthetic TTS narration; not a live human-narrated screen recording.
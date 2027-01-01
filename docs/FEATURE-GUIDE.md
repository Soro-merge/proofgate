# Proofgate — Feature Guide

Full inventory of what actually ships, grouped by area. Verified against the
shipped build: `guard` **3.0.0** built from this repository, with real command
outputs recorded on **2026-12-24** (Windows; commands are cross-platform) —
see `docs/tour/onboarding.md` for the recorded transcripts. v1 evidence
(testnet, release assets, dashboards) was verified earlier and is preserved
where noted. v2 verification (CI, `Proofgate Demo`, the `v2.0.0` release, Pages
deploy and live checks) is recorded in `docs/verification/v2-policy-gate.md`;
v3 verification in `docs/verification/v3-project-policy.md`. Anything
limited or unverified is marked here instead of being implied.

**Re-verification in this session (2026-12-31):** every CLI command below was
run against the committed `bin/guard.exe` (prints `guard 3.0.0`; its
`tool_binary_hash` is
`e31dab2cb637421fdeb6e800b9dc82ce3cb05adaaeb2b716571eb4ce3f2c5489`) and
matched the outputs recorded in this guide: `guard scan` on all four fixture
pairs, `guard scan --format sarif --sarif-out`, `guard policy check` (strict
on vulnerable, strict on remediated + wasm gate, waiver-demo active and
expired, rule overrides), `guard policy init` (fresh write, and refusal to
overwrite without `--force`, exit `2`), `guard wasm inspect` / `guard wasm
diff` (forward, reverse and doc-only), `guard attest` (offline) and `guard
verify` (7 `MATCH` lines; zeroed `report_digest` → `MISMATCH report_digest`,
exit `1`), plus `python scripts/validate-schemas.py` (`8 files, 4 schemas, 0
errors`). The live dashboard manifest at
https://soro-merge.github.io/proofgate/data/manifest.json reports
`schema_version: "proofgate-dashboard/3"`, `tool_version: "3.0.0"`, 13 bundles
and `source_commit: "7f42cad1998e441872adb2b4cb3d1d5f75292d98"`, so the public
site serves this build. **Not re-run in this session (marked unverified):**
`--broadcast` on-chain publication and live `stellar contract invoke` calls
(require the Stellar CLI plus a funded testnet identity — see section 15),
and macOS binary execution. The interactive HTML version of the guided tour
is `docs/tour/onboarding.html` (opens by double-click).

## 1. On-chain policy contracts (unchanged in v2 and v3)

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
section 1). Both are documented, not hidden. v2.0 and v3.0 change **no**
contract code and **no** prebuilt wasm.

## 2. `guard` CLI — global

| Feature | What it does | How to use it |
| --- | --- | --- |
| Version | Prints `guard <version>`; the shipped build is `3.0.0`. | `guard --version` → `guard 3.0.0` (exit `0`). |
| Exit codes | `0` pass/verified, `1` findings or mismatch (including policy `fail` and wasm-diff `fail`), `2` usage, IO, parse or invalid-config error. Errors print `guard: error: <message>` on stderr, never a panic. | Script against them; the CI smoke checks and the demo assert them. |
| Subcommands | `scan`, `policy check`, `policy init` *(v3)*, `attest`, `verify`, `wasm inspect`, `wasm diff`. | `guard --help` lists them. |

Report digests bind `tool_version`: a 3.0.0 scan digest differs from the same
scan under a 2.x binary, and v2 receipts verify with a v2 binary, not v3.
Intended and documented (`docs/design/v3-project-policy.md` §1).

### Verification snapshot — 2026-12-31, `bin/guard.exe` (`guard 3.0.0`)

| Command | Result |
| --- | --- |
| `guard --version` | `guard 3.0.0`, exit `0` |
| `guard --help` | Lists `scan`, `attest`, `verify`, `wasm`, `policy`, `help` |
| `guard scan --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate` | `high=4 medium=2 low=0 \| verdict=fail`, 6 findings, digest `a4c68303…c5127`, exit `1` |
| `guard scan --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate` | `high=0 medium=0 low=0 \| verdict=pass`, digest `554570af…2849e1`, exit `0` |
| `guard scan --baseline fixtures/auth-helper/baseline --candidate fixtures/auth-helper/candidate` | `2 file(s) \| high=0 medium=0 low=0 \| verdict=pass`, digest `a7294c4a…873ce`, exit `0` |
| `guard scan --baseline fixtures/type-break/baseline --candidate fixtures/type-break/candidate` | `high=0 medium=2 low=0 \| verdict=pass`, 2 `entrypoint-type-changed`, digest `2088a807…c08`, exit `0` |
| `guard scan … --format sarif --sarif-out report.sarif` | SARIF 2.1.0 printed and written (`sarif written to report.sarif`), 10 rules, 6 results, exit `1`; `--format xml` → ``guard: error: unknown --format `xml`: expected one of text, json, sarif``, exit `2` |
| `guard policy check --config examples/policy/strict.json … --today 2026-12-23` (vulnerable) | 6 findings, verdict `fail`, digest `80e850b1…3d2f2d`, exit `1` |
| `guard policy check --config examples/policy/strict.json … --baseline-wasm contracts/prebuilt/guarded.wasm --candidate-wasm contracts/prebuilt/candidate.wasm` (remediated) | `wasm: verdict=pass changes=0`, verdict `pass`, digest `0f91c9cb…33e1f`, exit `0` |
| `guard policy check --config examples/policy/waiver-demo.json … --today 2026-12-23` | `waived=1`, `findings=5`, verdict `fail`, exit `1` |
| `guard policy check --config examples/policy/waiver-demo.json … --today 2028-01-01` | `expired_waiver: #0 upgrade-unprotected src/lib.rs (expired 2027-12-31)`, 6 findings, digest `80e850b1…3d2f2d`, verdict `fail`, exit `1` |
| Rule-override config (`upgrade-unprotected: off`, `entrypoint-signature-changed: high`) | `counts: high=4 medium=1 low=0 waived=0 ignored=1`, digest `01325978…7ff46`, verdict `fail`, exit `1` |
| `guard policy init --out proofgate.json` | `policy config written to proofgate.json`, exit `0`; re-run without `--force` → `guard: error: policy config proofgate.json already exists; pass --force to overwrite it`, exit `2` |
| `guard wasm inspect fixtures/wasm-spec-probe/probe.wasm` | sha256 `c6555c01…47bfb`, 2763 bytes, 5 functions + metadata, exit `0` |
| `guard wasm diff contracts/prebuilt/guarded.wasm contracts/prebuilt/candidate.wasm` | `verdict=pass \| changes=0`, exit `0` |
| `guard wasm diff contracts/prebuilt/registry.wasm contracts/prebuilt/registry-timelock.wasm` | `verdict=pass \| changes=7` (6 low entry-point additions + `wasm-type-added RotationRequest`), exit `0` |
| `guard wasm diff contracts/prebuilt/registry-timelock.wasm contracts/prebuilt/registry.wasm` | `verdict=fail \| changes=7` (7 high removals) |
| `guard attest … --out out/receipt.json` (offline) | receipt written, `wasm_hash: 69da5c21…d1ac51`, `(offline: not broadcast; re-run with --broadcast to publish)`, exit `0` |
| `guard verify --receipt out/receipt.json …` | 7 `MATCH` lines + `VERIFIED: every field in the receipt recomputes from the current source and wasm`, exit `0` |
| `guard verify --receipt out/tampered.json …` (digest zeroed) | `MISMATCH report_digest …`, `MISMATCH: at least one receipt field does not recompute - do not trust this attestation`, exit `1` |
| `python scripts/validate-schemas.py` | `schemas validated: 8 files, 4 schemas, 0 errors`, exit `0` |

Temporary files created for these checks were deleted afterwards; only this
documentation file and `docs/tour/onboarding.html` were added/changed by the
verification session.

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
| Report digest | Findings sorted by `(rule, file, line, id)`; no timestamps or absolute paths; `report_digest` is a SHA-256 over the canonical report, stable across repeated runs of the same tool version. | Recorded 2026-12-24 (guard 3.0.0): vulnerable pair `a4c68303470141ed73ca029cacc1299a346d7ca04f58b136c13e5a20a42c5127` (exit `1`), remediated pair `554570af687233d8e797b90a5cd0d2496b6612711eaf9f5b6eca9957722849e1` (exit `0`), auth-helper pair `a7294c4a03f65b673865cd0815b39f8690abccb3dffa4e684a52a8a9af0873ce` (exit `0`), type-break pair `2088a8075e705430141ef676f7fcc8d040b1f9e86b6855b43a62b55fdada0c08` (exit `0`). |
| Verdict | `fail` when any high-severity finding exists, else `pass` (scan-level; the policy gate applies its own threshold). | First text line: `guard 3.0.0 | 1 file(s) | high=4 medium=2 low=0 | verdict=fail`. |
| Test-only exclusion *(v3)* | `.rs` files under a `tests/` directory, `tests.rs` and `test.rs` files are skipped; items annotated `#[cfg(test)]` or `#[cfg(all(test, ...))]` are blanked out (spaces, newlines preserved so line numbers stay exact). `#[cfg(any(test, ...))]` and `#[cfg(not(test))]` remain scanned. `files_scanned` counts only production files. | Recorded: `fixtures/auth-helper` candidate has 2 files scanned, 0 findings — its `#[cfg(test)] mod tests` canaries (auth-less `upgrade`, reordered `DataKey`) are excluded. |
| Helper auth resolution *(v3)* | Authorisation is resolved across helper calls in the whole tree (name-based, least fixpoint): a function is auth-enforcing when its body contains `require_auth` or calls a helper for which **every** definition in the tree is auth-enforcing. Ambiguous names are conservative (a call only counts when all same-named definitions enforce auth); cycles without a direct check never become auth-enforcing. Limits: source-level heuristic, no control-flow/macro/trait/generic resolution; external helpers are invisible. | `fixtures/auth-helper`: `auth::require_admin(&env, &admin)` in `src/auth.rs` holding `admin.require_auth()` resolves for `upgrade`/`set_fee` → 0 findings. |
| Reachability-aware `upgrade-unprotected` *(v3)* | A function containing `update_current_contract` is protected when auth-enforcing (directly or via helpers), or when every call path from a public entry point passes through an auth-enforcing function. Reported (high) when reachable from a public entry point over an all-non-auth path (message names the entry point when it differs), or when an unreferenced private swap helper (no incoming calls). | Recorded unit tests cover direct public, indirect via non-auth helper, gated-by-auth-helper, and orphan cases. |

### Rule catalogue (10 rules, exact default severities)

Descriptions and default severities come from the SARIF rule metadata
(`crates/guard/src/sarif.rs`); detection logic is in `crates/guard/src/scan.rs`.
Order below is the SARIF catalogue order (index = `ruleIndex`).

| # | Rule id | Default severity | What it detects |
| --- | --- | --- | --- |
| 0 | `upgrade-unprotected` | high | `update_current_contract` reachable from a public entry point without any auth-enforcing function on the call path (v3: helper-aware + reachability); unreferenced private swap helpers stay flagged. |
| 1 | `auth-removed` | high | A public entry point required authorisation in the baseline and no longer does (v3: helper-aware). |
| 2 | `auth-added` *(v2)* | medium | A public entry point did not require authorisation in the baseline and now does; callers that do not sign will fail (v3: helper-aware). |
| 3 | `storage-key-drift` | high | `DataKey` variants were removed, reordered or inserted mid-list, so stored discriminants no longer line up. |
| 4 | `storage-key-type-changed` *(v2)* | high | A `DataKey` variant present in both trees changed its payload shape or type (e.g. `Foo` → `Foo(u64)`, `Foo(u64)` → `Foo(u32)`, tuple → struct); stored values may no longer decode. |
| 5 | `entrypoint-removed` | medium | A public entry point present in the baseline was removed, or its file was deleted, breaking existing callers. `__constructor` is excluded. |
| 6 | `entrypoint-visibility-changed` *(v2)* | medium | A public entry point exists in the candidate but is no longer `pub`. |
| 7 | `entrypoint-signature-changed` | medium | A public entry point parameter count changed between the baseline and the candidate. |
| 8 | `enum-variant-drift` | medium | A non-`DataKey` enum had variants removed, reordered or inserted mid-list. |
| 9 | `entrypoint-type-changed` *(v3)* | medium | A public entry point present in both trees kept its parameter count but a normalised parameter type or the return type changed (e.g. `pay(Env, Address, i128)` → `pay(Env, Address, u64)`, `tally() -> i128` → `tally() -> u64`). Whitespace, `self` receivers, `where` clauses and attributes are normalised away; in the v3.0.0 release binaries only compared when both sides are `pub`. |

**Unreleased `main` scanner refinements (after `55635d6`, same `guard 3.0.0` version string; not in the `v3.0.0` release assets):**
functions are paired by `impl` block first (`Type` for inherent impls, `Trait:Type` for trait impls) before falling back to a name match;
when any scanned function in the baseline or candidate is inside a `#[contractimpl]` block, entrypoint rules only consider methods of `#[contractimpl]` blocks (inherent `pub fn`, or trait-impl methods without `pub`; `__constructor` excluded) and ignore free helpers;
when no `#[contractimpl]` block exists anywhere, the legacy `pub fn` entrypoint rule applies (fixtures and synthetic tests unchanged);
`entrypoint-removed` resolution searches only the candidate crate owning the baseline file when its `Cargo.toml` directory still exists, and falls back to the whole candidate tree when the crate manifest is gone (crate rename).
Evidence: [`field-reports/real-scans-v5.md`](field-reports/real-scans-v5.md) (26 findings, 26 TP / 0 FP on the 20-pair corpus).

Deliberately compatible (never flagged): new entry points, and enum variants
appended at the end. Variant payload normalisation strips attributes/comments,
removes whitespace and the trailing comma; enum body splitting respects nested
`<>`, `()`, `{}`. Existing v1 fixture outputs are unchanged: the vulnerable
pair still yields exactly the same 6 findings (4 high, 2 medium); the new v3
fixtures behave as documented (`fixtures/auth-helper` 0 findings,
`fixtures/type-break` 2 medium `entrypoint-type-changed`, both exit `0`).

Malformed input handling: parser errors return `guard: error: ...`, exit `2`,
no panic (e.g. `fixtures/malformed`; reproduced in
`docs/verification/sabotage-windows.md` and unit tests).

## 4. SARIF 2.1.0 output (scan and policy)

| Feature | What it does | How to use it |
| --- | --- | --- |
| Scan document shape | `"$schema": "https://json.schemastore.org/sarif-2.1.0.json"`, `"version": "2.1.0"`, one run with `tool.driver` (`name: "Proofgate guard"`, `version: <tool version>`, `informationUri: https://github.com/Soro-merge/proofgate`) and `automationDetails.id: "guard-scan/"`. | `guard scan … --format sarif` (printed) or `--sarif-out <file>` (written). Recorded 2026-12-24 (guard 3.0.0) on the vulnerable pair: 10 rules, 6 results, exit `1`. |
| Scan rule metadata | All 10 rule ids in catalogue order, each with `id`, `name`, `shortDescription`, `fullDescription`, `helpUri` (this guide), `defaultConfiguration.level` and `properties.tags: ["security", "soroban-upgrade"]`. | Visible in the document; asserted by `crates/guard/src/sarif.rs` tests and the CI smoke check (`rules|length == 10`). |
| Policy document *(v3)* | Same shape with `automationDetails.id: "guard-policy/"` and **20 rules** (10 scan rules at index 0–9, then 10 wasm rules at index 10–19: `wasm-entrypoint-removed`, `wasm-entrypoint-signature-changed`, `wasm-entrypoint-added`, `wasm-type-removed`, `wasm-type-changed`, `wasm-type-extended`, `wasm-type-added`, `wasm-event-removed`, `wasm-event-changed`, `wasm-event-added`), so `ruleIndex` values are stable even when no wasm gate ran. Run properties carry `schema_version: "proofgate-policy-sarif/1"`, `policy_schema_version`, `policy_verdict`, `policy_digest`, `fail_on`, `wasm_fail_on`, `evaluated_on`, `effective_count`, `waived_count`, `ignored_count`, `wasm_change_count`. | `guard policy check … --format sarif` (printed) or `--sarif-out <file>` (written). Recorded 2026-12-24: strict/vulnerable 6 results (no suppressions), waiver-demo 6 results with 1 suppression, wasm downgrade 7 wasm results. |
| Policy results *(v3)* | Effective scan findings first (sorted by `(rule, file, line, id)`), then waived scan findings (same order, plus `suppressions: [{kind: "external", status: "accepted", justification: <reason>}]` and `properties {waiverIndex, expires}`), then wasm changes (sorted by `(rule, subject, message)`, `locations[0].logicalLocations[0].fullyQualifiedName = <subject>`, message `` `<subject>`: <message> ``, fingerprint `proofgateWasmChangeId/v1`). Ignored findings are omitted from results (count still in run properties). | Visible in `policy-report.sarif`; asserted by `scripts/build-site.py` on every dashboard build. |
| Results | `ruleId`, `ruleIndex` (index into the rules array), `level`, `message.text`, `locations[0].physicalLocation` (`artifactLocation.uri` relative path + `region.startLine`), `partialFingerprints["proofgateFindingId/v1"]`, `properties` (`findingId`, `severity`, `function` omitted when absent). | Recorded result order on the vulnerable pair: `auth-removed-1` (idx 1, error), `auth-removed-2` (idx 1, error), `entrypoint-removed-1` (idx 5, warning), `entrypoint-signature-changed-1` (idx 7, warning), `storage-key-drift-1` (idx 3, error), `upgrade-unprotected-1` (idx 0, error). |
| Severity mapping | `high` → `error`, `medium` → `warning`, `low` → `note`. | `level_for()` in `crates/guard/src/sarif.rs`; unit-tested. |
| Sorting & determinism | Results sorted by `(rule, file, line, id)`; no timestamps, no absolute paths, no machine-specific data; repeated runs produce identical bytes. | Unit tests in `crates/guard/src/sarif.rs`; `scripts/build-site.py` re-checks structure on every dashboard build. |
| Not auto-uploaded | The composite action produces `report.sarif` but does **not** upload it to GitHub code scanning. Wiring `github/codeql-action/upload-sarif` is left to the caller (design doc §7). | In your workflow: `uses: github/codeql-action/upload-sarif` with the action's `sarif-path` output. |

## 5. `guard policy check` (v2, extended in v3) and `guard policy init` (v3)

```
guard policy check --config <proofgate.json> --candidate <dir> [--baseline <dir>]
                   [--baseline-wasm <a.wasm> --candidate-wasm <b.wasm>]
                   [--format text|json|sarif|markdown] [--out <policy-report.json>]
                   [--sarif-out <policy-report.sarif>] [--summary-out <policy-summary.md>]
                   [--today YYYY-MM-DD]
guard policy init [--out <proofgate.json>] [--force]
```

| Feature | What it does | How to use it |
| --- | --- | --- |
| `--config` (required) | Path to a `proofgate-policy/1` JSON config. | `--config examples/policy/strict.json`. |
| `--candidate` (required) / `--baseline` (optional) | Source trees, same semantics as `guard scan`. | As in the scan step. |
| `--baseline-wasm` / `--candidate-wasm` | Optional wasm interface gate; **must be given together** (one side alone → exit `2`). Runs `wasm::diff`; changes with severity ≥ `wasm.fail_on` fail the gate. | `--baseline-wasm contracts/prebuilt/guarded.wasm --candidate-wasm contracts/prebuilt/candidate.wasm`. |
| `--format` | `text` (default), `json`, `sarif` *(v3)* or `markdown` *(v3)*. Unknown → exit `2`. | Text ends with `policy_digest: <hex>` and `verdict: pass|fail`. `sarif` prints the policy SARIF document; `markdown` prints the GFM step summary (stdout bytes are identical to the `--sarif-out`/`--summary-out` files). |
| `--out` | Always writes the JSON policy report regardless of `--format`; prints `policy report written to <path>` on stderr. | `--out policy-report.json`. |
| `--sarif-out` *(v3)* | Writes the policy SARIF 2.1.0 document (trailing newline); prints `policy sarif written to <path>` on stderr. | `--sarif-out policy-report.sarif`. |
| `--summary-out` *(v3)* | Writes the Markdown step summary (trailing newline); prints `policy summary written to <path>` on stderr. Intended for appending to `$GITHUB_STEP_SUMMARY`. | `--summary-out policy-summary.md`. |
| `--today` | Evaluation date used **only** for waiver expiry; must be a real calendar date `YYYY-MM-DD`; default is the current UTC date. | `--today 2026-12-24` for reproducible CI/dashboard runs. |
| Exit codes | `0` pass, `1` fail, `2` usage/IO/config error. | Recorded 2026-12-24 (guard 3.0.0): strict on vulnerable `1`, strict on remediated + wasm `0`, waiver demo `1`, type-break strict `1`. |
| `guard policy init` *(v3)* | Writes a valid starter config (pretty-printed, trailing newline): `$schema` (Pages URL), `schema_version: "proofgate-policy/1"`, `fail_on: "medium"`, `rules: {}`, `wasm: {fail_on: "high"}`, `waivers: []`. Creates parent directories; refuses to overwrite an existing file without `--force` (exit `2`); prints `policy config written to <path>` and exits `0`. Default `--out proofgate.json`. | `guard policy init --out proofgate.json`; the generated file passes the policy validator and `schemas/policy.schema.json`. |

### Policy config — `proofgate-policy/1`

Reference: `examples/policy/strict.json` and `examples/policy/waiver-demo.json`.

| Field | Required | Default | Meaning |
| --- | --- | --- | --- |
| `$schema` *(v3)* | no | — | Optional non-empty schema URL (e.g. `https://soro-merge.github.io/proofgate/schemas/policy.schema.json`) for editor validation. Accepted and **ignored semantically**; not part of `policy_digest`. An empty/whitespace-only value → exit `2`. |
| `schema_version` | yes | — | Must be exactly `proofgate-policy/1`. |
| `fail_on` | no | `high` | Finding threshold: `low`, `medium` or `high`. |
| `rules` | no | `{}` | Map of rule id → `off`, `low`, `medium` or `high`. Keys must be one of the 10 rule ids. `off` moves findings to `ignored`; a severity replaces the finding's severity (finding `id` unchanged). |
| `wasm.fail_on` | no | `high` | Wasm change threshold when the wasm gate is used. |
| `waivers[]` | no | `[]` | Each entry requires `rule` (known rule id), `file` (relative path as printed by the scanner) and `reason` (non-empty string); optional `function` (non-empty string — blank is rejected, exit `2`), `line` (positive integer), `expires` (`YYYY-MM-DD` real calendar date). |

Unknown fields are rejected at every level (`deny_unknown_fields`). Validation
errors → exit `2` with a clear message, never a panic: bad schema version, bad
`fail_on`, unknown rule id, invalid severity, empty `reason`/`file`/`function`,
`line: 0`, invalid `expires`, empty `$schema`, unpaired wasm paths, invalid
`--today`. Config files must be UTF-8 **without BOM** (a BOM fails JSON
parsing with exit `2` — recorded 2026-12-22; watch out for Windows editors
that add one).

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
| `schema_version`, `tool_version`, `policy_schema_version` | Always `proofgate-policy-report/1`, the CLI version (`3.0.0`), `proofgate-policy/1`. |
| `evaluated_on` | The date used for waiver expiry (`--today` or current UTC). |
| `policy_digest` | SHA-256 of canonical JSON over `schema_version`, `tool_version`, `policy_schema_version`, `fail_on`, `wasm_fail_on`, effective `findings`, `waived`, `ignored`, `wasm`, `verdict`. **Excludes `evaluated_on`** and (v3) the optional `$schema`: the same outcome digests identically on any day; expiring a waiver changes the outcome and therefore the digest. Recorded 2026-12-24 (guard 3.0.0, `--today 2026-12-23`): strict/vulnerable `80e850b1…f2d`, strict/remediated+wasm `0f91c9cb…3e1f`, waiver-demo (active) `0ed30fb0…4f0`, strict/type-break `318b0c7e…6aa`, wasm-downgrade `73a90539…68d`. |
| `verdict`, `fail_on`, `wasm_fail_on` | `pass`/`fail` and the effective thresholds. |
| `counts` | `high`, `medium`, `low` (effective findings), `waived`, `ignored`, `wasm_high`, `wasm_medium`, `wasm_low`. |
| `scan` | `report_digest` (raw scan report digest), `scan_verdict` (raw scan verdict), `findings` (effective, sorted), `waived[]` (`finding`, `waiver_index`, `reason`, `expires` or null), `ignored[]` (`finding`, `reason`). Sorted by `(rule, file, line, id)`. |
| `wasm` | `null`, or the full `wasm::diff` JSON (`schema_version`, `tool_version`, `baseline_sha256`, `candidate_sha256`, `changes`, `verdict`). |
| `unused_waivers[]`, `expired_waivers[]` | `waiver_index`, `rule`, `file`, `expires` (or null). |
| `failures[]` | Human-readable strings, empty on pass, e.g. `"6 finding(s) at or above fail_on=medium"`, `"2 wasm change(s) at or above wasm fail_on=high"`. |

Recorded text output (2026-12-24, guard 3.0.0, waiver demo, `--today 2026-12-23`):
`counts: high=3 medium=2 low=0 waived=1 ignored=0 …`, one `waived:` line with
reason and expiry, `failures: - 5 finding(s) at or above fail_on=medium`,
`verdict: fail`, exit `1`. With `--today 2028-01-01` the waiver expires:
`expired_waiver: #0 upgrade-unprotected src/lib.rs (expired 2027-12-31)`,
6 effective findings, same digest as the strict policy. The v3 Markdown
summary (`--format markdown` / `--summary-out`) renders the same outcome as a
GFM document: `# Proofgate policy check: FAIL`, digest/counts table, failures,
effective/waived findings tables and (when the wasm gate ran) the wasm table;
recorded 2026-12-24, stdout bytes identical to the `--summary-out` file.

Limits: waivers are a local/CI policy feature; there is no on-chain waiver
enforcement (the registry still enforces quorum + delay on whatever receipt is
submitted). `--today` affects only waiver expiry; it is excluded from the
digest by design.

## 6. Published JSON Schemas (v3)

| Feature | What it does | How to use it |
| --- | --- | --- |
| `schemas/policy.schema.json` | Strict JSON Schema 2020-12 for `proofgate-policy/1` configs (`additionalProperties: false`): `$schema` optional non-empty string, `schema_version` enum, `fail_on` enum, `rules` over the 10 rule ids, waiver `reason` pattern requiring non-whitespace, `line` minimum 1, `expires` pattern `^\d{4}-\d{2}-\d{2}$` (real-calendar validation stays in the CLI). | Editors fetch it via the `$schema` field; published at `https://soro-merge.github.io/proofgate/schemas/policy.schema.json` after the Pages deploy. |
| `schemas/report.schema.json` | Strict `guard-report/1` scan report (findings/summary/verdict/digest). | Validate any `report.json`. |
| `schemas/policy-report.schema.json` | Strict `proofgate-policy-report/1` including waived/ignored findings, waiver refs, counts, nullable wasm diff (`anyOf` object/null), with `$defs` for shared finding/change shapes. | Validate any `policy-report.json`. |
| `schemas/receipt.schema.json` | Strict `guard-receipt/1` receipt. | Validate any `receipt.json`. |
| `scripts/validate-schemas.py` | Validates every schema with the real `jsonschema` package (Draft 2020-12), plus `examples/policy/*.json`, `docs/demo/report.json` and `docs/demo/receipt.json`; with `--data-dir <dir>` also every `report.json`, `policy-report.json`, `receipt.json` and policy config found under a built dashboard data directory. Exit `0` success, `1` validation failure, `2` missing dependency (`pip install jsonschema`). Deterministic; runs in CI after the site build. | `python scripts/validate-schemas.py`; `python scripts/validate-schemas.py --data-dir public/data`. Recorded 2026-12-24: `schemas validated: 8 files, 4 schemas, 0 errors` (repo) and `23 files, 4 schemas, 0 errors` (`--data-dir public/data`), both exit `0`. |

## 7. `guard attest` / `guard verify`

| Feature | What it does | How to use it |
| --- | --- | --- |
| `guard attest` | Scans source, hashes the wasm, writes a receipt JSON. Offline by default. | `guard attest --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate --wasm contracts/prebuilt/candidate.wasm --contract-id <C…> --admin-id <G…> --attester <alias> --registry <C…> [--out out/receipt.json]`. |
| Receipt schema | `schema_version`, `network`, `registry`, `contract_id`, `admin_id`, `wasm_hash`, `report_digest`, `tool_binary_hash`, `tool_version`, `severity_counts {high, medium, low}`, `verdict`, `invoke_command` (the exact stellar CLI command that publishes it). | Recorded 2026-12-24 (guard 3.0.0): `wasm_hash: 69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51`, `report_digest: 554570af…849e1`, `tool_version: 3.0.0`, exit `0`, `(offline: not broadcast; re-run with --broadcast to publish)`. |
| Live broadcast | `--broadcast` resolves the attester alias through the Stellar CLI (`stellar keys address`) and invokes `attest` on the registry. | Add `--broadcast`. Requires Stellar CLI on PATH and a configured identity. One real broadcast is recorded: tx `1a0133b1d3b10f5a2c37560298b9785e6ae5fae9ac9b02e9bb18e1c28e6d0d6e`. |
| `guard verify` | Recomputes scan digest, wasm SHA-256, verdict, severity counts and tool version from current source + wasm and compares every field to the receipt. Fails on any mismatch. | `guard verify --receipt out/receipt.json --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate --wasm contracts/prebuilt/candidate.wasm` → seven `MATCH` lines + `VERIFIED: every field in the receipt recomputes from the current source and wasm`, exit `0` (recorded 2026-12-24 with the 3.0.0 receipt). Tampered digest → `MISMATCH report_digest`, exit `1`. |
| Defaults | `--network testnet`, `--out out/receipt.json`. | Override with flags. |

## 8. `guard wasm inspect` / `guard wasm diff`

| Feature | What it does | How to use it |
| --- | --- | --- |
| `guard wasm inspect` | Decodes the compiled wasm's `contractspecv0` (exported functions, public structs/unions/enums/error enums/events, docs) and `contractmetav0`/`contractenvmetav0` metadata. Also lists heuristic `storage_key_candidates` (names only, from pooled data-section literals — not a layout). `--format text|json` (default text); unknown format → exit `2`; `--out <file>` also writes the JSON record. | Recorded 2026-12-24 (guard 3.0.0): `guard wasm inspect fixtures/wasm-spec-probe/probe.wasm` → `sha256=c6555c01…7bfb`, 2763 bytes, 5 functions, struct `Record`, union `Choice`, enum `Mode`, error enum `Fail`, event `Transfer`, exit `0`. |
| `guard wasm diff` | Compares the exported interface of two compiled wasms (doc strings and `__constructor` changes ignored). High (`fail`, exit `1`): `wasm-entrypoint-removed`, `wasm-entrypoint-signature-changed`, `wasm-type-removed`, `wasm-type-changed`, `wasm-event-removed`, `wasm-event-changed`. Low (compatible): added entry points/types/events, and `wasm-type-extended` (enum case appended at the end). `--format text|json` (default text); unknown format → exit `2`; `--out <file>` writes the JSON record. | Recorded 2026-12-24 (guard 3.0.0): `registry.wasm` → `registry-timelock.wasm` = `verdict=pass | changes=7` (six low additions + `RotationRequest`), exit `0`; reverse = `fail`, 7 high, exit `1`; `guarded.wasm` → `candidate.wasm` = `pass`, 0 changes (doc-only). |
| Limitation | Public-interface only. Storage layouts are **not** recovered: the storage-key enum is not in the spec, discriminants/value types are erased, data-section strings are pooled without boundaries (`docs/research/wasm-storage-layout.md`). | Stated on every wasm bundle in the dashboard too. |

## 9. GitHub composite action v3 (`.github/actions/proofgate`)

The action scans, always writes SARIF, and — when given a policy `config` —
runs the policy gate, writes the policy SARIF and Markdown summary, and
enforces its verdict.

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
| `policy-sarif-path` *(v3)* | Path to `policy-report.sarif` (empty without `config`). |
| `policy-summary-path` *(v3)* | Path to `policy-summary.md` (empty without `config`). |

### Behaviour

| Feature | What it does |
| --- | --- |
| Scan step | Runs `guard scan --out report.json --format json`; fails with exit `2` on an empty report or an unexpected exit code. |
| SARIF step *(v2)* | Always runs `guard scan --format sarif --sarif-out report.sarif`; fails on empty SARIF or unexpected exit code. |
| Annotations | Emits GitHub annotations per finding: high → `::error`, medium → `::warning`, low → `::notice`, with file and line. |
| Attestation | When all five attestation inputs are set, builds an **offline** receipt (`receipt.json`), exposes `receipt-path`, uploads `<artifact-name>-receipt`. The action never broadcasts. |
| Policy gate *(v2, extended v3)* | When `config` is set, runs `guard policy check --config … --format json --out policy-report.json --sarif-out policy-report.sarif --summary-out policy-summary.md` (with the wasm pair when both wasm inputs are set); passing only one wasm input fails with `::error` and exit `2`. Validates both new files exist, exposes `sarif-path`/`summary-path`, appends `policy-summary.md` to `$GITHUB_STEP_SUMMARY` when set, prints `.failures[]` and records the policy outputs. |
| Artifacts | `<artifact-name>`: `report.json` + `report.sarif` (30-day retention); `<artifact-name>-receipt`: `receipt.json`; `<artifact-name>-policy`: `policy-report.json` + `policy-report.sarif` + `policy-summary.md` *(v3)*. All uploaded `always()` when produced. |
| Enforcement | Final steps exit `1` when the scan exit code is not `0` or the policy exit code is not `0`, with `::error` messages pointing at the artifacts. |

Limits: the action shell steps use bash and `jq` (present on GitHub-hosted
Ubuntu runners); Windows/macOS runners are not supported by the action wrapper.
The action does not broadcast on-chain and does not upload SARIF to GitHub code
scanning (caller's job). **Live-run verification of the v2 action on
GitHub-hosted runners:** `Proofgate Demo` run 51153462968 (attempt 2, all 8 jobs
passed); evidence in `docs/verification/v2-policy-gate.md`. v3 action behaviour
(policy SARIF/summary outputs and artifact files) is asserted by the v3
`Proofgate Demo` jobs — run IDs in `docs/verification/v3-project-policy.md`.
The v1 action behaviour (scan, receipt, annotations, enforcement) was verified
in `Proofgate Demo` runs — see `docs/verification/ci-and-release.md`.

## 10. CI, release and Pages workflows

| Workflow | What it does |
| --- | --- |
| `ci.yml` | On push/PR: `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace`, installs pinned Stellar CLI 30.1.0 (prebuilt, SHA-256 checked), builds all four contracts (registry, registry-timelock, guarded, candidate), builds the CLI, runs **policy gate and SARIF smoke checks** (strict/vulnerable → exit 1, verdict `fail`, 6 findings; strict/remediated + wasm → exit 0, pass, 0 findings, wasm pass 0 changes; waiver-demo → exit 1, 1 waived, 5 findings; SARIF on vulnerable → version 2.1.0, 10 rules, 6 results; **v3 additions:** auth-helper scan exit 0 with 0 findings, type-break scan exit 0 with 2 medium `entrypoint-type-changed`, strict policy on type-break exit 1 with 2 medium, policy SARIF structure (20 rules; waiver-demo has 1 suppression; summary contains PASS/FAIL), `guard policy init` round-trip), builds the dashboard site (`build-site.py`, which itself asserts every bundle), **installs `jsonschema==4.26.0` and runs `scripts/validate-schemas.py --data-dir` on the built data (v3)**, runs the offline demo twice (prebuilt binary + clean `cargo run` fallback), and syntax-checks the blocked-upgrade reproducer. |
| `proofgate-demo.yml` | On push/PR to `main`: expected-fail consumer check (`examples/consumer` vs `fixed`, exit 1), expected-pass check (exit 0), and six composite-action jobs: local pass, local fail (`continue-on-error`), offline attestation, downloaded release binary (**v3:** also runs the strict policy config and asserts v3 outputs/policy SARIF/summary/driver 3.0.0/20 rules), **policy pass + SARIF** (asserts `policy-verdict`/`policy-exit-code`/`policy-digest`/`sarif-path`/`policy-sarif-path`/`policy-summary-path` and artifact contents incl. `policy-report.sarif` + `policy-summary.md`; summary PASS/FAIL text; 20-rule SARIF), **policy fail** (remediated source pair + breaking wasm diff `registry-timelock.wasm` → `registry.wasm`: scan passes, so only the policy gate fails the action; asserts action failure, `policy-verdict=fail`, `policy-exit-code=1`, 0 scan findings, wasm `fail` with 7 changes, 7 SARIF wasm results). |
| `release.yml` | On `v*` tags: builds Linux x86_64, macOS Intel (`macos-15-intel`), macOS Apple Silicon (`macos-15`), Windows x86_64 CLI binaries with `.sha256` files; macOS jobs smoke-test the binary (`--version`, remediated scan exit 0, vulnerable scan exit 1); a `wasms` job packages the three prebuilt wasms + `SHA256SUMS.txt`. `v1.0.0-hackathon`, `v2.0.0` and `v3.0.0` each produced 12 assets (verified; run IDs in the verification docs). |
| `pages.yml` | On push to `main` touching `site/**`, `scripts/build-site.py`, `schemas/**` *(v3)*, `fixtures/**`, `contracts/prebuilt/**`, `examples/policy/**` or the workflow itself (plus manual dispatch): builds the CLI, runs `build-site.py` with `GITHUB_SHA`, deploys `public/` to GitHub Pages. This is how the live dashboard gets v3 content — after merge to `main`. |

## 11. Read-only hosted dashboard v3

Static GitHub Pages site at https://soro-merge.github.io/proofgate/ — generated
by `scripts/build-site.py` from real `guard` runs, deployed by `pages.yml` from
`main`. The live site is up and its manifest
(https://soro-merge.github.io/proofgate/data/manifest.json, fetched
2026-12-31) reports `schema_version: "proofgate-dashboard/3"`,
`tool_version: "3.0.0"`, `source_commit:
"7f42cad1998e441872adb2b4cb3d1d5f75292d98"` (the final commit) and 13 bundles,
so v3 content is live (v3 Pages deploy run IDs in
`docs/verification/v3-project-policy.md`; final rebuild recorded in
`DONE.md`). No backend, no
write endpoints, no wallet, no transactions; CSP `default-src 'self';
img-src 'self' data:`; no inline scripts. All frontend behaviours below were
verified against `site/index.html` and `site/app.js` in this repository and on
the live deploy (verification in `docs/verification/v3-project-policy.md`).

| Feature | What it does | How to use it |
| --- | --- | --- |
| Manifest | `proofgate-dashboard/3`: `tool_version`, `guard_binary_sha256`, `source_commit`, `bundles[]` (id, title, kind, summary, notes, commands, artifacts with role/label/path/sha256/bytes, results with exit codes). | `public/data/manifest.json` after a build; recorded 2026-12-24: schema `proofgate-dashboard/3`, tool `3.0.0`, 13 bundles. |
| 13 bundles | `vulnerable-fixture` (scan, exit 1), `remediated-fixture` (scan, exit 0), `scan-auth-helper` *(v3)* (scan, exit 0, 0 findings — helper auth + cfg(test) exclusion), `scan-entrypoint-type-changed` *(v3)* (scan, exit 0, 2 medium), `remediated-attestation` (offline attest + verify, 0/0), `tampered-receipt` (verify-mismatch, exit 1), `wasm-registry-upgrade` (diff, pass, 7 low), `wasm-guarded-doc-only` (diff, pass, 0), `wasm-registry-downgrade` (diff, fail, 7 high), `policy-strict-vulnerable` (policy, fail, 6 findings), `policy-remediated-pass` (policy + wasm gate, pass, 0/0), `policy-waiver-demo` (policy, fail, 1 waived + 5 findings), `policy-entrypoint-type-changed` *(v3)* (policy, fail, 2 medium). Scan bundles also carry `report.sarif`; policy bundles carry `policy-report.sarif` and `policy-summary.md` *(v3)*. | Browse cards or hash links, e.g. `#/policy-strict-vulnerable`. |
| Published schemas *(v3)* | `schemas/` is copied to `<out>/schemas/`, so `/schemas/policy.schema.json` etc. are served with the dashboard. | `https://soro-merge.github.io/proofgate/schemas/policy.schema.json` after deploy. |
| Home: search | Search box matches title, id and summary (case-insensitive substring). | Type in "Search bundles" (placeholder "Title, id, or summary"). |
| Home: kind filter + sort | Kind dropdown (All kinds + the five kinds); sort: Default order / Title A–Z / Kind. | Dropdowns in the filter toolbar. |
| Home: live count, empty state, clear | "Showing N of M bundles" updates as you filter (`role=status`); "No bundles match these filters." empty state; "Clear filters" button resets and refocuses search. | Visible on the home view. |
| Home: rule reference | Collapsible "Rule reference" table: all 10 rules *(v3)* with default-severity badges and one-line descriptions (static `RULE_CATALOGUE` array at the top of `site/app.js`, in SARIF catalogue order). | Expand the `<details>` element on the home view. |
| Bundle cards | Cards show kind, title, summary and an asynchronously hydrated verdict loaded from each bundle's artifacts; verdict load failures surface as an alert banner. | Click a card or open its hash route. |
| Detail: commands + copy | Reproducible commands per bundle, each with a Copy button ("Copy" → "Copied"/"Copy failed", with a clipboard fallback). | Click Copy next to a command. |
| Detail: artifacts | Artifact list with human role labels, including `SARIF 2.1.0`, `Policy report (JSON)`, `Policy config (JSON)`, `Policy SARIF 2.1.0` *(v3)*, `Policy summary (Markdown)` *(v3)*, plus report/receipt/verify/diff labels; each artifact shows sha256 and size from the manifest. | Open a bundle and scroll to artifacts. |
| Detail: scan view | Verdict, severity stats, findings table, report digest, SARIF artifact. | `#/vulnerable-fixture`, `#/scan-auth-helper`, `#/scan-entrypoint-type-changed`. |
| Detail: attestation / verify-mismatch views | Receipt fields (wasm hash, report digest, tool binary hash, severity counts), verification log; the tampered bundle shows the rejection. | `#/remediated-attestation`, `#/tampered-receipt`. |
| Detail: wasm-diff view | Verdict bar, baseline/candidate hashes, changes table with severity badges. | `#/wasm-registry-downgrade`. |
| Detail: policy view | Verdict bar, policy digest + raw scan report digest; stat tiles: Fail on, Wasm fail on, Evaluated on, High/Medium/Low, Waived, Ignored, Wasm changes (when evaluated); "Why it failed" callout listing `failures`; "Effective findings" table; "Waived findings" table (Rule/ID, Severity, Location, Function, Reason, Expires — "no expiry" when null); "Ignored findings" table; "Expired waivers"/"Unused waivers" subsections; "Wasm interface diff" subsection when the wasm gate ran; policy SARIF and Markdown summary artifact rows *(v3)*. | `#/policy-strict-vulnerable`, `#/policy-remediated-pass`, `#/policy-waiver-demo`, `#/policy-entrypoint-type-changed`. |
| Routing | Hash routing (`#/…`, `hashchange` listener), "Report not found" page for unknown ids, error page when the manifest cannot load. | Edit the URL hash. |
| Generator | `scripts/build-site.py` runs the real CLI and asserts every expected exit code, verdict, count, SARIF structure (version, driver version, rule ids, results count, policy SARIF properties/suppressions) and policy outcome; `TODAY = "2026-12-23"` is passed as `--today` so policy artifacts are reproducible; stdout JSON is compared against the `--out` artifact. `/public` is generated at build time and gitignored. | `python scripts/build-site.py --guard target/release/guard --out public`; `ci.yml` and `pages.yml` run it. Recorded 2026-12-24: `build-site: wrote 13 bundles`, exit `0`. |

## 12. Policy reference and examples

| File | What it is |
| --- | --- |
| `examples/policy/strict.json` | Reference policy: `$schema` (Pages URL), `fail_on: "medium"`, `wasm.fail_on: "high"`, no overrides or waivers. Used by the strict bundles and CI smoke checks. |
| `examples/policy/waiver-demo.json` | Waiver demo: `$schema`, `fail_on: "medium"` plus one waiver for `upgrade-unprotected` / `src/lib.rs` / function `upgrade`, reason "Demo waiver: shows an explicit, auditable suppression; the other five hazards still fail the gate", `expires: "2027-12-31"`. |

## 13. Repo scripts and docs

| Feature | What it does | How to use it |
| --- | --- | --- |
| Offline replay demo | Six stages: vulnerable scan (fail), remediated scan (pass), offline receipt, recompute verification, tampered-receipt rejection, testnet evidence. Uses `bin/guard` / `bin\guard.exe` if present, else `cargo run -p guard`. Requires **guard 3.x**: both scripts abort with exit `2` and a download hint if `guard --version` is not `guard 3.*` (the archived `v1.0.0-hackathon` asset is `guard 0.1.0`). | `bash scripts/demo.sh` or `powershell -ExecutionPolicy Bypass -File scripts/demo.ps1`; `--live` / `-Live` broadcasts a fresh attestation (needs Stellar CLI + `guard-attester3`). |
| Real-output clip | MP4/GIF rendered from the actual Windows clean-clone terminal log; narrated 92 s demo from real recorded outputs (synthetic TTS; not a live screen capture). | `docs/media/proofgate-demo.mp4`, `.gif`, `proofgate-demo-narrated.mp4`, notes in `proofgate-demo-narration.md`. |
| Blocked-upgrade reproducer | Calls guarded `upgrade` with an unattested wasm hash; simulation rejects it; read-only. | `bash scripts/reproduce-blocked-upgrade.sh` / `.ps1`. |
| Dashboard generator | See section 11. | `python scripts/build-site.py`. |
| Schema validator *(v3)* | See section 6. | `python scripts/validate-schemas.py [--data-dir <dir>]`. |
| Doc link checker | Offline stdlib script: checks every local Markdown link in README/CHANGELOG/CONTRIBUTING/ROADMAP/docs/schemas/examples/fixtures (ignores http, anchors, fenced code); CI step runs it after schema validation. | `python scripts/check-doc-links.py`. |
| Corpus scan harness | Reproducible real-world scan over public Soroban repos with the guard 3.0.0 binary; see `docs/field-reports/real-scans-v3.md`. | `python scripts/corpus-scan-v3.py`. |
| Docs | Feature guide (this file), guided tour (`docs/tour/onboarding.md`, interactive HTML version `docs/tour/onboarding.html` — double-click to open, Back/Next + arrow keys, offline), dashboard tour (`docs/tour/dashboard-onboarding.html`), living roadmap (`ROADMAP.md`), verification index (`docs/verification/README.md`), positioning (`docs/positioning.md`), threat model (`docs/threat-model.md`), v3 design contract (`docs/design/v3-project-policy.md`), v2 design contract (`docs/design/v2-policy-gate.md`), changelog (`CHANGELOG.md`), contributing (`CONTRIBUTING.md`), extending (`docs/EXTENDING.md`). | Linked from the README. |

## 14. Evidence and documentation

| Feature | What it does | How to use it |
| --- | --- | --- |
| Live testnet evidence | Real contract IDs, deploy/attestation/upgrade tx hashes, blocked/forged simulation failures, re-run commands. Frozen v1 proof: `docs/evidence/testnet.md`, `deployments/testnet.json`. G5 hardened contracts deployed 2026-12-31: `docs/evidence/testnet-v3.md`, `deployments/testnet-v3.json` (`registry-hardened` `CDINC6JF6JAIAAQDXIPTX3XGVSJ7CCFAJLYLVXXKY3XA4JIINWCKL3RM`, `guarded-v2` proof `CBL24H4MXZWOTCRD4D7LLPPMIJOR7PNNQEYULRF4WFUQ63RWINXMKJNC`, active `CBFV3DBEMFUBJ3XGPQKW27GSWKE2ZERNG2H57ODEGZC44WF2GGXA2YAK`). | `docs/evidence/testnet.md`, `deployments/testnet.json`, `docs/evidence/testnet-v3.md`, `deployments/testnet-v3.json`. |
| Real field scans | Historical `guard 0.1.0` report (2026-12-18): SDF upgradeable example (PASS), OpenZeppelin lazy-v1 (PASS), OpenZeppelin lazy-v1→v2 (one real medium finding), vulnerable control (6 findings). Current `guard 3.0.0` corpus report: see `docs/field-reports/real-scans-v3.md` (real public repos, per-finding TP/FP/UNCLEAR labels, reproducible script). | `docs/field-reports/real-scans-v3.md`, `docs/field-reports/real-scans.md`, `oz-lazy-v1-to-v2.json`. |
| Verification logs | Windows clean-clone demo, Git Bash demo, sabotage/malformed checks, CI/release evidence, hardening (E1/E2), delay proof (E3), rotation proof (E4), dashboard (E6) — historical v1 records; v2 and v3 records are current. | `docs/verification/README.md` (index); current: `v3-project-policy.md` (§10 has the real CI/release/Pages run IDs), `v2-policy-gate.md`. |
| Judging evidence map | v1 `v1.0.0-hackathon` snapshot (6 rules, 17 tests); archive banner at the top points to the current v3 evidence. | `docs/judging-evidence.md`. |
| Submission record | 2026-12-18 DoraHacks text preserved as the historical record, plus dated v3.0.0 addendum; live Build 55387 video and link fields saved 2027-01-01 while signed in as owner `eleven-smg` (API-confirmed: `demo_video_url` raw `demo-video.mp4`, repo, live site, narrated demo; description refreshed 2027-01-01 with current verified build facts and "What this addresses" / "Production readiness" headings). | `docs/submission.md`, `docs/verification/dorahacks-submission.md`, `docs/submission/dorahacks-submission.json`, `docs/submission-dorahacks.png`. |
| Guided tour | Numbered command-by-command walkthrough with expected output recorded from guard 3.0.0. | `docs/tour/onboarding.md`. |

## 15. Defaults, limits and things that do not exist

- Defaults: scan format `text`; policy format `text`, `--today` = current UTC
  date; attest output `out/receipt.json`, network `testnet`; action artifact
  `proofgate-report` (plus `-receipt` and `-policy`), version `latest`,
  artifact retention 30 days; dashboard `TODAY = 2026-12-23`.
- Disabled/conditional: composite attestation steps are skipped unless all
  five attestation inputs are supplied; policy steps and policy artifacts are
  skipped unless `config` is set; `--live` demo exits early without Stellar
  CLI; macOS/Windows runners are not supported by the composite action.
- Not implemented (design doc §7, explicitly not claimed): wasm
  storage-layout recovery (public interface extraction/diffing exists via
  `guard wasm inspect`/`diff`; internal storage layout is not recoverable from
  wasm — `docs/research/wasm-storage-layout.md`); control-flow/data-flow
  analysis and module-path/type/trait/generic/macro resolution for auth
  helpers (name-based resolution across the tree is the documented heuristic);
  mainnet deployment; a hosted write service or attestation backend; on-chain
  policy enforcement of waivers (waivers are local/CI only); automatic SARIF
  upload to GitHub code scanning inside the composite action; ZK proofs;
  GitHub Marketplace listing; on-chain broadcast from the GitHub Action;
  human-recorded screen capture (the TTS narrated demo remains as recorded).
- Rotation authority equals quorum authority (2-of-3): the timelock registry
  does not survive a two-key compromise — stated in the design doc, not hidden.
- Not verified by execution on this machine: macOS binaries were built on
  native runner labels and their Mach-O CPU types were checked (`x86_64` vs
  `arm64`), but the binaries were not executed on macOS hardware here.
- Not re-run in the 2026-12-31 verification session (marked **unverified
  here**): `guard attest --broadcast` on-chain publication. The frozen v1/v2
  on-chain evidence remains `docs/evidence/testnet.md` and
  `deployments/testnet.json`. The G5 hardened contracts
  (`contracts/registry-hardened`, `contracts/guarded-v2`) were deployed to
  Stellar testnet on 2026-12-31 with real transaction hashes recorded in
  `deployments/testnet-v3.json` and `docs/evidence/testnet-v3.md`; that
  deployment includes live `stellar contract invoke` calls (quorum, delay gate,
  and upgrade). No mainnet deployment and no third-party audit exist yet.
- Verified by real runs on 2026-12-24 (details in
  `docs/verification/v3-project-policy.md`): local 70 tests, fmt/clippy clean,
  all fixture/policy CLI checks above, dashboard build (13 bundles) and schema
  validation. CI, release and live-site run IDs are recorded in the
  verification doc once those runs complete.
- Submitted: DoraHacks Build https://dorahacks.io/build/55387 (`review_status: 1`,
  under review). Video and link fields were saved on 2027-01-01 and confirmed
  from the public API; evidence in `docs/verification/dorahacks-submission.md`,
  `docs/submission/dorahacks-submission.json`, `docs/submission-dorahacks.png`.
- Corpus audit (2026-01-01): the 11 v5 zero-finding pairs were manually
  audited — 9 true negatives, 2 false negatives (`Kinlock-Org/kinlock-contracts`,
  `Stellar-Policy-Pay/contracts`); see
  `docs/verification/corpus-zero-finding-audit.md`.
- Recorded: an optional narrated 92.1-second demo
  (`docs/media/proofgate-demo-narrated.mp4`) built from real recorded outputs
  with synthetic TTS narration; not a live human-narrated screen recording.
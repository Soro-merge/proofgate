# Proofgate v3.0.0 — Project-aware analysis and CI-native policy reporting

Verification evidence for the v3.0 phase (roadmap items E15–E20, design contract
`docs/design/v3-project-policy.md`). Every command output below was recorded on
**2026-12-24 from real runs** of the built binary `target/release/guard.exe`
(`guard 3.0.0`, SHA-256
`e31dab2cb637421fdeb6e800b9dc82ce3cb05adaaeb2b716571eb4ce3f2c5489`) on Windows.
CI, release, live-site and Demo-rerun results are recorded in §10 with their real
GitHub run IDs; nothing is asserted that has not actually run.

Toolchain: cargo/rustc 1.100.1, Python 3.11.9, `jsonschema` 4.26.0, PyYAML
6.0.3. Guard exit codes: `0` pass/verified, `1` findings/mismatch/fail,
`2` usage/IO/parse/config error.

## 1. What shipped (E15–E20)

| Item | Deliverable | Status |
| --- | --- | --- |
| E15 | Scanner v3: helper auth resolution, reachability-aware `upgrade-unprotected`, test-code exclusion, `entrypoint-type-changed` (10 rules), new `fixtures/auth-helper` + `fixtures/type-break` | DONE (local + ci) |
| E16 | Policy reporting v3: `--format text\|json\|sarif\|markdown`, `--sarif-out`, `--summary-out`, `guard policy init`, optional `$schema` | DONE (local + ci) |
| E17 | JSON Schemas (`schemas/*.schema.json`) + `scripts/validate-schemas.py` | DONE (local + ci) |
| E18 | Composite action v3 outputs + workflow updates (`ci.yml`, `proofgate-demo.yml`, `pages.yml`) | DONE (ci 51632363857, Demo 51632363801 attempt 2 all 8 jobs, Pages 51632363924) |
| E19 | Dashboard v3: 13 bundles, policy SARIF/summary artifacts, `schemas/` published, frontend `/3` + 10 rules | DONE (local build + Pages deploy, verified live) |
| E20 | `guard 3.0.0`, CHANGELOG/README/FEATURE-GUIDE/EXTENDING/onboarding, demo regen, this doc | DONE (release 51633569544, 12 assets, `latest` = v3.0.0) |

## 2. Local build, format and lint

| Check | Command | Result |
| --- | --- | --- |
| Format | `cargo fmt --all -- --check` | exit `0` (clean) |
| Lint | `cargo clippy -p guard --all-targets -- -D warnings` | clean (no warnings) |
| Unit tests | `cargo test -p guard` | **70 passed; 0 failed** (52 v2-era + 7 v2 + 11 v3 scanner tests) |
| Version | `guard --version` | `guard 3.0.0` (exit `0`) |

The 11 new v3 scanner tests cover: `entrypoint-type-changed` param/return
detection, arity/visibility/whitespace/self/where/attribute normalisation,
deterministic digests; helper auth resolution across files (positive, ambiguous
name, `Self::helper`, auth-less cycle); reachability-aware
`upgrade-unprotected` (direct public, indirect non-auth, gated-by-auth,
orphan); `#[cfg(test)]`/`cfg(all(test,...))` blanking with line preservation,
`any`/`not` kept, `tests/` dirs and `tests.rs`/`test.rs` skipped;
`extract_called_ids` path/nested handling; cfg(test) inside comments/strings.

## 3. Scanner fixture outputs (real runs, guard 3.0.0)

| Fixture | Command | Exit | Findings | `report_digest` |
| --- | --- | --- | --- | --- |
| vulnerable | `scan --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate` | `1` | 6 (4 high, 2 medium) | `a4c68303470141ed73ca029cacc1299a346d7ca04f58b136c13e5a20a42c5127` |
| remediated | `scan --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate` | `0` | 0 | `554570af687233d8e797b90a5cd0d2496b6612711eaf9f5b6eca9957722849e1` |
| auth-helper *(v3)* | `scan --baseline fixtures/auth-helper/baseline --candidate fixtures/auth-helper/candidate` | `0` | 0 (2 files scanned) | `a7294c4a03f65b673865cd0815b39f8690abccb3dffa4e684a52a8a9af0873ce` |
| type-break *(v3)* | `scan --baseline fixtures/type-break/baseline --candidate fixtures/type-break/candidate` | `0` | 2 medium `entrypoint-type-changed` | `2088a8075e705430141ef676f7fcc8d040b1f9e86b6855b43a62b55fdada0c08` |

The vulnerable pair still yields exactly 6 findings (4 high, 2 medium) and the
remediated pair 0 — unchanged from v2 apart from the `tool_version` binding in
the digest. The auth-helper fixture proves helper auth resolution (the
`#[cfg(test)]` canaries — auth-less `upgrade`, reordered `DataKey` — are
excluded; `auth::require_admin` in `src/auth.rs` resolves for `upgrade` and
`set_fee`). The type-break fixture proves `entrypoint-type-changed`:
`pay` amount `i128`→`u64` (line 19) and `tally` return `i128`→`u64` (line 24),
both medium, scan verdict `pass` (no high findings).

Scan SARIF on the vulnerable pair: version `2.1.0`, driver `Proofgate guard`
`3.0.0`, **10 rules**, **6 results**, exit `1`.

## 4. Policy gate outputs (real runs, guard 3.0.0, `--today 2026-12-23`)

| Case | Config / inputs | Exit | Verdict | `policy_digest` |
| --- | --- | --- | --- | --- |
| strict / vulnerable | `examples/policy/strict.json`, vulnerable pair | `1` | fail (6 effective, 4 high 2 medium) | `80e850b1e05a63dbbce05e6d60b6155def0f49990ab465bc993a8b64563d2f2d` |
| strict / remediated + wasm | `strict.json`, remediated pair, `guarded.wasm`→`candidate.wasm` | `0` | pass (0 findings, wasm pass 0 changes) | `0f91c9cbbd8ba21417efc6c444e285e6fe154213ad347b080f11aba71bb33e1f` |
| waiver demo (active) | `waiver-demo.json`, vulnerable pair | `1` | fail (5 effective + 1 waived) | `0ed30fb0ebb8b734463417ba94f4794a6bab7f28525bb7f02b5a1140944fa4f0` |
| waiver demo (expired, `--today 2028-01-01`) | `waiver-demo.json`, vulnerable pair | `1` | fail (6 effective, waiver expired) | `80e850b1…f2d` (== strict) |
| strict / type-break *(v3)* | `strict.json`, type-break pair | `1` | fail (2 medium) | `318b0c7eb9b1fe17440d133592a4827eaca8417af7480ad6372527f708f126aa` |
| wasm downgrade gate | `strict.json`, remediated pair, `registry-timelock.wasm`→`registry.wasm` | `1` | fail (7 wasm changes) | `73a905397cbc691b4b112fdb4020b6572ef909d9912c6b2284b0cea06a21368d` |
| rule override | inline config (`upgrade-unprotected: off`, `entrypoint-signature-changed: high`) | `1` | fail (4 high, 1 medium, 1 ignored) | `01325978851e87e8c6cb7b15e2ad5f2a5daffb6a770f9b8a49710929e717ff46` |

### 4.1 Policy SARIF 2.1.0 (v3)

`policy check --format sarif --sarif-out policy-report.sarif` produces a
deterministic document verified structurally:

- `$schema` schemastore URL, `version: "2.1.0"`, one run;
- `tool.driver`: `name: "Proofgate guard"`, `version: "3.0.0"`,
  `informationUri`;
- `automationDetails.id: "guard-policy/"`;
- **20 rules** (10 scan at `ruleIndex` 0–9, 10 wasm at 10–19), unique ids;
- `runs[0].properties`: `schema_version: "proofgate-policy-sarif/1"`,
  `policy_schema_version: "proofgate-policy/1"`, `policy_verdict`,
  `policy_digest` (matches the JSON report), `fail_on`, `wasm_fail_on`,
  `evaluated_on`, `effective_count`, `waived_count`, `ignored_count`,
  `wasm_change_count`;
- strict/vulnerable: 6 results, all `policy: "effective"`, no `suppressions`,
  sorted by rule id, first result `auth-removed` / `auth-removed-1`;
- waiver-demo: 6 results, **1 suppression** (`ruleId: upgrade-unprotected`,
  `suppressions[0].kind: "external"`, `status: "accepted"`, justification from
  the config, `properties {policy: "waived", waiverIndex: 0, expires:
  "2027-12-31"}`);
- type-break: 2 results, both `entrypoint-type-changed`, `level: "warning"`;
- wasm downgrade: 7 results, all `policy: "wasm"`, `ruleIndex >= 10`, each with
  `locations[0].logicalLocations[0].fullyQualifiedName`;
- `--format sarif` stdout bytes are **identical** to the `--sarif-out` file;
  repeated runs produce identical bytes (determinism).

### 4.2 Policy Markdown summary (v3)

`policy check --format markdown --summary-out policy-summary.md` produces a GFM
summary; stdout bytes are identical to the `--summary-out` file. Recorded first
lines (strict/vulnerable):

```text
# Proofgate policy check: FAIL

**Policy digest:** `80e850b1e05a63dbbce05e6d60b6155def0f49990ab465bc993a8b64563d2f2d`
**Evaluated on:** 2026-12-23 | **Fail on:** medium | **Wasm fail on:** high | **Tool:** guard 3.0.0

| Effective high | Effective medium | Effective low | Waived | Ignored | Wasm high | Wasm medium | Wasm low |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 4 | 2 | 0 | 0 | 0 | 0 | 0 | 0 |

## Failures
- 6 finding(s) at or above fail_on=medium
```

The remediated+wasm case renders `# Proofgate policy check: PASS`. The summary
includes effective/waived findings tables (pipes escaped), a wasm interface
diff table when the gate ran, and unused/expired waiver lists.

### 4.3 `guard policy init` (v3)

- `policy init --out <nested>/proofgate.json` → exit `0`, creates parent dirs,
  writes the starter config (`$schema` Pages URL, `schema_version
  proofgate-policy/1`, `fail_on: "medium"`, `rules: {}`, `wasm: {fail_on:
  "high"}`, `waivers: []`), trailing newline; prints `policy config written to
  <path>`.
- Re-run without `--force` → exit `2` (refuses to overwrite).
- `--force` → exit `0` (overwrites).
- The generated config passes `policy check` (round-trip) and validates against
  `schemas/policy.schema.json`.

### 4.4 Config validation (v3, exit `2` with clear messages)

| Invalid input | Observed stderr |
| --- | --- |
| unknown `--format xml` | `guard: error: unknown --format \`xml\`: expected one of text, json, sarif, markdown` |
| `"$schema": "  "` (blank) | ``invalid policy config …: `$schema` must not be empty`` |
| unknown field `bogus` | ``parsing policy config …: unknown field `bogus`, expected one of `$schema`, `schema_version`, `fail_on`…`` |
| waiver `function: "  "` (blank) | ``invalid policy config …: waivers[0] has an empty `function``` |

## 5. JSON Schemas and validator (E17)

| Check | Command | Result |
| --- | --- | --- |
| Repo artifacts | `python scripts/validate-schemas.py` | `schemas validated: 8 files, 4 schemas, 0 errors`, exit `0` |
| Built dashboard data | `python scripts/validate-schemas.py --data-dir public/data` | `schemas validated: 23 files, 4 schemas, 0 errors`, exit `0` |

The four schemas (`policy`, `report`, `policy-report`, `receipt`) are strict
JSON Schema 2020-12 (`additionalProperties: false`) and are themselves valid
Draft 2020-12 schemas. `examples/policy/{strict,waiver-demo}.json` carry the
`$schema` field and validate. Missing `jsonschema` → exit `2`; a validation
failure → exit `1`.

## 6. Demo artifacts regenerated with 3.0.0

| File | Command | Result |
| --- | --- | --- |
| `docs/demo/report.json` | `guard scan --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate --format json` | `tool_version: "3.0.0"`, verdict `fail`, 6 findings (4 high, 2 medium), `report_digest` `a4c68303…5127` |
| `docs/demo/receipt.json` | `guard attest` (offline) on the remediated pair | `tool_version: "3.0.0"`, verdict `pass`, `report_digest` `554570af…849e1`, `wasm_hash` `69da5c21…ac51` |

`guard verify --receipt docs/demo/receipt.json --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate --wasm contracts/prebuilt/candidate.wasm`
→ seven `MATCH` lines (`tool_version: receipt=3.0.0 recomputed=3.0.0`) +
`VERIFIED: every field in the receipt recomputes from the current source and
wasm`, exit `0`.

## 7. Dashboard build (E19)

`python scripts/build-site.py --guard target/release/guard.exe --out public`
→ exit `0`:

```text
build-site: wrote 13 bundles to .../public
build-site: manifest .../public/data/manifest.json
build-site: guard 3.0.0 sha256=e31dab2cb637421fdeb6e800b9dc82ce3cb05adaaeb2b716571eb4ce3f2c5489
  - vulnerable-fixture [scan] guard scan=1
  - remediated-fixture [scan] guard scan=0
  - scan-auth-helper [scan] guard scan=0
  - scan-entrypoint-type-changed [scan] guard scan=0
  - remediated-attestation [attestation] guard attest (offline)=0,guard verify=0
  - tampered-receipt [verify-mismatch] guard verify (tampered)=1
  - wasm-registry-upgrade [wasm-diff] guard wasm diff=0
  - wasm-guarded-doc-only [wasm-diff] guard wasm diff=0
  - wasm-registry-downgrade [wasm-diff] guard wasm diff=1
  - policy-strict-vulnerable [policy] guard policy check=1
  - policy-remediated-pass [policy] guard policy check=0
  - policy-waiver-demo [policy] guard policy check=1
  - policy-entrypoint-type-changed [policy] guard policy check=1
```

Manifest `schema_version: proofgate-dashboard/3`, `tool_version: 3.0.0`, 13
bundles. `schemas/` copied to `public/schemas/` (4 files). Policy bundles carry
`policy-report.sarif` (label "Policy SARIF 2.1.0") and `policy-summary.md`
(label "Policy summary (Markdown)"). The generator asserts every exit code,
verdict, count, scan/policy SARIF structure and policy outcome.

Frontend `site/app.js`: `MANIFEST_SCHEMA = 'proofgate-dashboard/3'`,
`RULE_CATALOGUE` 10 rules (incl. `entrypoint-type-changed`), role labels add
`Policy SARIF 2.1.0` and `Policy summary (Markdown)`. `node --check site/app.js`
clean; `python -m py_compile scripts/build-site.py` clean.

### 7.1 Screenshots and tour (E19)

Seven fresh 1280-wide screenshots captured with headless Chromium (Playwright)
against the local build served on `http://127.0.0.1:8765`:
`docs/media/dashboard-{home,tampered,scan-sarif,policy-strict,policy-waiver,
policy-pass,policy-type-break}.png` (74–95 KB each).

`docs/tour/dashboard-onboarding.html` regenerated: title `(v3)`, **11 steps**,
**7 embedded base64 PNGs** (zero network), Back/Next/arrow-key/dot navigation.
Verified from `file://` with Playwright: loads, title `Proofgate dashboard -
guided tour (v3)`, Next/Back/ArrowRight/ArrowLeft navigate, **zero non-file/data
network requests**, **zero console/page errors**.

## 8. Workflows (E18) — local syntax verified

All four workflow/action files parse as YAML (PyYAML) and all **39 bash `run`
blocks** pass `bash -n`:

- `.github/actions/proofgate/action.yml`: new outputs `policy-sarif-path` /
  `policy-summary-path`; policy step runs `--sarif-out policy-report.sarif
  --summary-out policy-summary.md`, validates both files, appends the summary to
  `$GITHUB_STEP_SUMMARY`, uploads `policy-report.sarif` + `policy-summary.md` +
  `policy-report.json` in the `-policy` artifact.
- `ci.yml`: `jsonschema==4.26.0` install + `validate-schemas.py --data-dir`
  after the site build; SARIF rule counts updated to 10; new smoke checks
  (auth-helper exit 0/0 findings, type-break exit 0/2 medium, strict policy on
  type-break exit 1/2 medium, policy SARIF 20 rules + waiver-demo 1 suppression
  + summary PASS/FAIL, `policy init` round-trip).
- `proofgate-demo.yml`: release-binary job adds the strict policy config and
  asserts v3 outputs/policy SARIF/summary/driver 3.0.0/20 rules; policy
  pass/fail jobs assert the new outputs and artifact files; scan SARIF driver
  3.0.0 / 10 rules.
- `pages.yml`: triggers on `schemas/**`.

Real GitHub-hosted runs: ci 51632363857 (success), Proofgate Demo 51632363801
(attempt 2: all 8 jobs success), Pages 51632363924 (success), release 51633569544
(success, 12 assets); full table in §10.

## 9. Frozen / unchanged (verified untouched)

The following are **not** modified by v3: the `v1.0.0-hackathon` tag/release,
v1 spike contracts, `deployments/testnet.json`, `docs/evidence/testnet.md`,
DoraHacks Build 55387, historical field reports, recorded media
(`docs/media/proofgate-demo*`, `frames/*`), `contracts/prebuilt/*`, and the v2
evidence `docs/verification/v2-policy-gate.md`. No on-chain contract code or
prebuilt wasm changed.

## 10. CI, release and live-site verification

Recorded 2026-12-24 against commit `82235d9` (pushed to `main`) and tag
`v3.0.0`. Honesty rule: only runs that actually completed are asserted.

| Run ID | Workflow | Trigger | Result |
| --- | --- | --- | --- |
| 51632363857 | `ci` | push `main` | **success** (`test` job 2m19s: fmt, clippy, workspace tests, contract builds, policy/SARIF smoke, schema validation, dashboard build, demo) |
| 51632363801 | `Proofgate Demo` | push `main` | attempt 1: 7/8 jobs success, `Composite Action (download release binary)` failed at 6s — the documented bootstrap race (the then-latest release was `v2.0.0`, which lacks the v3 policy SARIF/summary flags). **Attempt 2 (rerun after the `v3.0.0` release): all 8 jobs success**, including `Composite Action (download release binary)` in 11s against the verified v3.0.0 Linux binary with `config: examples/policy/strict.json` |
| 51632363924 | `Proofgate Dashboard` (Pages) | push `main` | **success** (1m11s) — deployed v3 content |
| 51633569544 | `release` | tag `v3.0.0` | **success** — all 5 jobs (windows/macos-aarch64/macos-x86_64/linux CLI + prebuilt wasms); **12 assets**; `releases/latest` = `v3.0.0` |
| 51640628885 | `ci` | push `main` (docs commit `552f8db`) | **success** (59s) |
| 51640628781 | `Proofgate Demo` | push `main` (docs commit `552f8db`) | **success** (48s, all 8 jobs including `download release binary` against v3.0.0) |

### 10.1 Live-site checks (verified after the Pages deploy)

- `https://soro-merge.github.io/proofgate/data/manifest.json` →
  `schema_version: proofgate-dashboard/3`, `tool_version: 3.0.0`, **13 bundles**.
- `https://soro-merge.github.io/proofgate/schemas/policy.schema.json` →
  **HTTP 200**, 2637 bytes.

### 10.2 Release assets (v3.0.0)

12 assets on the `v3.0.0` release: `guard-linux-x86_64` (+`.sha256`),
`guard-macos-aarch64` (+`.sha256`), `guard-macos-x86_64` (+`.sha256`),
`guard-windows-x86_64.exe` (+`.sha256`), `candidate.wasm`, `guarded.wasm`,
`registry.wasm`, `SHA256SUMS.txt`. `gh api repos/Soro-merge/proofgate/releases/latest`
→ `tag_name: v3.0.0`.

## 11. Known gaps (honest)

- **E7 external adoption**: 0 stars/forks/watchers/external contributors/
  issues/PRs/mentions; download/view/clone counts include owner/CI and are not
  adoption evidence. Externally blocked, unchanged.
- **E9 Drips Wave**: `Soro-merge/soroban-mergeguard` is not among the approved
  repos in the public Wave API; the watcher cron only monitors. Externally
  blocked, unchanged.
- macOS binaries are built on native runner labels and their Mach-O CPU types
  were checked, but were not executed on macOS hardware on this machine.
- Auth resolution is a documented source-level heuristic (name-based, no
  control-flow/macro/trait/generic/module-path resolution); ambiguity is
  conservative.

# E10–E14 — Proofgate 2.0: policy-as-code and CI-native gate (2026-12-22)

Post-v1 phase **V2** (roadmap items E10–E14). Everything below was executed for
real on 2026-12-22. The local binary was `target\release\guard.exe`
(`guard 2.0.0`, SHA-256 `759f9f7e46b6221c30e2155eced02730290bf7f70c6cf7d76eb7d2096ecd3fc7`)
on Windows; CI ran on GitHub-hosted `ubuntu-latest` runners (see section 10).
Design contract: [`docs/design/v2-policy-gate.md`](../design/v2-policy-gate.md).

Freeze respected: the submitted `v1.0.0-hackathon` tag/release, the contracts
and prebuilt wasms (`contracts/prebuilt/*`), `deployments/testnet.json`, the
testnet evidence, the field reports and the recorded media are unchanged.

## 1. What shipped

| Artifact | Purpose |
| --- | --- |
| `crates/guard/src/scan.rs` | Scanner v2: three new rules (`storage-key-type-changed`, `auth-added`, `entrypoint-visibility-changed`), per-variant `DataKey` payload shapes, nested-comma-safe enum splitting. Existing fixture outputs unchanged. |
| `crates/guard/src/sarif.rs` | Deterministic SARIF 2.1.0 renderer: 9-rule catalogue in fixed order, severity levels, ruleIndex, locations, fingerprints. |
| `crates/guard/src/policy.rs` | `guard policy check`: `proofgate-policy/1` validation, rule overrides, waivers with expiry, optional wasm gate, `proofgate-policy-report/1` output, deterministic `policy_digest`, text renderer. |
| `crates/guard/src/main.rs` | `scan --format text\|json\|sarif` + `--sarif-out`; `policy check` subcommand; unknown `--format` exits 2 for scan/wasm inspect/wasm diff. |
| `crates/guard/Cargo.toml` | Version `2.0.0` (contracts stay at `0.1.0`). |
| `examples/policy/strict.json`, `examples/policy/waiver-demo.json` | Reference policy configs (fail_on medium + wasm gate; one expiring waiver with mandatory reason). |
| `scripts/build-site.py` | Dashboard generator v2: 10 real bundles, `report.sarif` on scan bundles, 3 policy bundles evaluated at `TODAY = 2026-12-22`, assertions on every exit code/verdict/count/SARIF shape. |
| `site/index.html`, `site/app.js`, `site/style.css` | Dashboard frontend v2: manifest schema `proofgate-dashboard/2`, search / kind filter / sort / live count / empty state / Clear, copy-command buttons, collapsible 9-rule reference, policy detail views, SARIF artifact labels. |
| `.github/actions/proofgate/action.yml` | Composite action v2: inputs `config`, `baseline-wasm`, `candidate-wasm`; outputs `sarif-path`, `policy-verdict`, `policy-digest`, `policy-report-path`, `policy-exit-code`; SARIF step + policy step + policy artifact + verdict enforcement. |
| `.github/workflows/ci.yml`, `proofgate-demo.yml`, `pages.yml` | CI policy/SARIF smoke checks; two new composite-action policy jobs (pass + fail); Pages trigger watches `examples/policy/**`. |
| `docs/demo/report.json`, `docs/demo/receipt.json` | Regenerated with the 2.0.0 binary. |
| `README.md`, `CHANGELOG.md`, `docs/FEATURE-GUIDE.md`, `docs/EXTENDING.md`, `docs/tour/onboarding.md`, `docs/tour/dashboard-onboarding.html` | Updated from the shipped build and real recorded outputs. |

## 2. Local build, tests and lint

| Check | Result |
| --- | --- |
| `cargo test -p guard` | **52 passed, 0 failed** (28 before v2; 24 new tests) — finished in 11.14 s |
| `cargo fmt -p guard -- --check` | clean (exit 0) |
| `cargo clippy -p guard --all-targets -- -D warnings` | clean (exit 0) |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean (exit 0) |
| `cargo build --release -p guard` | success; `target\release\guard.exe --version` → `guard 2.0.0` |
| Guard binary SHA-256 | `759f9f7e46b6221c30e2155eced02730290bf7f70c6cf7d76eb7d2096ecd3fc7` |

No new crate dependencies were added for v2.

## 3. E10 — scanner v2 rules and fixture parity

| Rule | Default severity | Detects |
| --- | --- | --- |
| `storage-key-type-changed` | high | a `DataKey` variant present in both baseline and candidate whose payload shape changed (unit ↔ tuple, different tuple types, struct payload change); emitted once per changed variant on the candidate enum line. `storage-key-drift` still handles removal/reorder/mid-insert independently. |
| `auth-added` | medium | an entry point that did **not** call `require_auth` in the baseline and does in the candidate. |
| `entrypoint-visibility-changed` | medium | a public function (excluding `__constructor`) that is no longer `pub` in the candidate. |

Unit tests cover positive and negative cases for each rule (unit→tuple, tuple
type change, struct change; whitespace-only and appended-variant negatives;
`auth-removed` not misreported as `auth-added`; renamed/non-pub cases), enum
splitting with commas inside nested `<>`, `()`, `{}`.

Real output on the unchanged fixtures:

| Pair | Exit | Findings | Counts | `report_digest` |
| --- | --- | --- | --- | --- |
| `fixtures/vulnerable/baseline` → `candidate` | 1 | 6 | high=4, medium=2, low=0 | `d14d520d19f149fa9b8fc8511eb1d9416fec38feecf331bb200b37e5272894d2` |
| `fixtures/remediated/baseline` → `candidate` | 0 | 0 | high=0, medium=0, low=0 | `bc300c4e2289f82bbf7192c3468c99bb08d2cffd8d3b8f30fbbaeac7b531fec2` |

## 4. E11 — SARIF 2.1.0 output

`guard scan --format sarif` prints the document; `--sarif-out <file>` writes it
(and `--format json --out report.json` still writes the JSON report
independently of `--format`). The 9 rules are listed in the catalogue order
`upgrade-unprotected, auth-removed, auth-added, storage-key-drift,
storage-key-type-changed, entrypoint-removed,
entrypoint-visibility-changed, entrypoint-signature-changed,
enum-variant-drift`; severity maps high→error, medium→warning, low→note;
results are sorted by `(rule, file, line, id)` and carry
`ruleIndex`, relative `uri` + `startLine`, and
`partialFingerprints["proofgateFindingId/v1"]`. The document contains no
timestamps or absolute paths, and two runs produce byte-identical output.

Real artifacts written by the generator run in section 6:

| Artifact | Bytes | SHA-256 | Contents |
| --- | --- | --- | --- |
| `data/vulnerable-fixture/report.sarif` | 12023 | `b51f80897a3859448a7f53a751f2acbf7a08563b8258ddc7dd8347763532dc8a` | version `2.1.0`, `$schema` `https://json.schemastore.org/sarif-2.1.0.json`, driver `Proofgate guard 2.0.0`, 9 rules, 6 results |
| `data/remediated-fixture/report.sarif` | 7188 | `945bcbb2b98fd32138a453b98e979972bb96d3ea2250c0f7e793bf783880fdf1` | version `2.1.0`, 9 rules, 0 results |

Unknown `--format` values exit 2 with a clear message for `scan`
(`expected one of text, json, sarif`), `wasm inspect` / `wasm diff` and
`policy check` (`expected text or json`).

## 5. E12 — policy-as-code (`guard policy check`)

Config schema `proofgate-policy/1` (unknown fields rejected at every level):
`fail_on` (optional, default `high`; `low|medium|high`), `rules` map of known
rule id → `off|low|medium|high`, optional `wasm.fail_on` (default `high`),
`waivers[]` with required `rule` (known), `file`, non-empty `reason`, optional
`function`, positive `line`, `expires` (`YYYY-MM-DD`, real calendar date).
`--baseline-wasm` and `--candidate-wasm` must be given together. Report schema
`proofgate-policy-report/1` records verdict, thresholds, counts, effective
`scan.findings`, `scan.waived` (waiver index, reason, expiry),
`scan.ignored`, `wasm` (full diff or `null`), `unused_waivers`,
`expired_waivers`, `failures`, and a deterministic `policy_digest` that
excludes `evaluated_on`.

Real runs (`target\release\guard.exe`, Windows, 2026-12-22):

| # | Scenario | Command (abridged) | Exit | Verdict | Result |
| --- | --- | --- | --- | --- | --- |
| 1 | strict on vulnerable | `--config examples/policy/strict.json --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate --today 2026-12-22` | 1 | fail | 6 effective findings (high=4, medium=2, low=0), waived=0, ignored=0, `wasm: not evaluated`, failure `6 finding(s) at or above fail_on=medium`, `policy_digest` `ef17f7e11cc5b62a5f4ff4771613dfc8cf9ca1865024130ba39f73cb137947d0` |
| 2 | strict on remediated + wasm gate | `--config examples/policy/strict.json --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate --baseline-wasm contracts/prebuilt/guarded.wasm --candidate-wasm contracts/prebuilt/candidate.wasm --today 2026-12-22` | 0 | pass | 0 findings, failures empty, wasm verdict `pass` with 0 changes (`guarded.wasm` sha256 `368da719…`, `candidate.wasm` sha256 `69da5c21…`), `policy_digest` `beb200d03ac4f8bedd14e457095b22c895cf908ca9769d68fbc01f42b59b6d00` |
| 3 | waiver demo | `--config examples/policy/waiver-demo.json --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate --today 2026-12-22` | 1 | fail | 5 effective findings (high=3, medium=2), 1 waived (`upgrade-unprotected-1`, `waiver_index` 0, expires `2027-12-31`, reason from the config), failures `5 finding(s) at or above fail_on=medium`, `policy_digest` `b95752cd24194dba7e11372b4a5d6407a42371b83dd31efa549409ae68ac7bff` |
| 4 | expired waiver | same as #3 with `--today 2028-01-01` | 1 | fail | waiver expired: waived=0, `expired_waivers` has 1 entry, 6 effective findings (high=4, medium=2); `policy_digest` equals #1 (`ef17f7e1…947d0`), showing the digest is driven by the outcome, not the date |
| 5 | rule overrides | temp config disabling one rule and raising another | 1 | fail | e.g. `high=4 medium=1 ignored=1`; disabled findings move to `scan.ignored` (unit-tested and recorded in `docs/tour/onboarding.md` Step 8) |

Determinism: repeated runs with the same inputs and `--today` produced
identical `policy_digest` values. Digest unit tests confirm the digest is
independent of `evaluated_on` when nothing expires and changes when the
outcome changes.

Error paths (all exit **2**, clean stderr, no panic; verified locally on
2026-12-22):

```text
guard: error: unknown --format `xml`: expected one of text, json, sarif            (scan)
guard: error: unknown --format `xml`: expected text or json                        (wasm diff, policy check)
guard: error: parsing policy config ...: unknown field `extra`, expected one of `schema_version`, `fail_on`, `rules`, `wasm`, `waivers`
guard: error: --baseline-wasm and --candidate-wasm must be given together or not at all
guard: error: invalid --today `2026-02-30`: expected a real calendar date YYYY-MM-DD
```

Other rejected configs covered by unit tests: wrong schema, invalid
`fail_on`/`wasm.fail_on`/rule severity, unknown rule id in `rules` or a
waiver, missing/blank `reason`, `line: 0`, unknown fields at top level,
inside `wasm`, and inside a waiver.

## 6. E13 — dashboard generator (real 2.0.0 run)

Command: `python scripts/build-site.py --guard target\release\guard.exe --out <temp dir>` — exit 0.

- Wrote **10 bundles** with manifest `schema_version: "proofgate-dashboard/2"`,
  `tool_version: "2.0.0"`, `guard_binary_sha256: 759f9f7e46b6…fc7`.
  (`source_commit` is populated from the CI commit at deploy time; it is empty
  for a local run outside GitHub Actions.)
- Bundle order: `vulnerable-fixture` (scan, exit 1), `remediated-fixture`
  (scan, exit 0), `remediated-attestation` (attestation, 0/0),
  `tampered-receipt` (verify-mismatch, 1), `wasm-registry-upgrade` (wasm-diff,
  0), `wasm-guarded-doc-only` (wasm-diff, 0), `wasm-registry-downgrade`
  (wasm-diff, 1), `policy-strict-vulnerable` (policy, 1),
  `policy-remediated-pass` (policy, 0), `policy-waiver-demo` (policy, 1).
- Artifact roles: scan = `report` + `sarif`; attestation = `report` +
  `receipt` + `verify`; verify-mismatch = `receipt` + `verify`; wasm-diff =
  `diff`; policy = `policy-report` + `policy-config`.
- Every policy run uses `--format json --out <artifact> --today 2026-12-22`;
  the generator asserts the printed JSON equals the `--out` file, the
  `evaluated_on` date, and the verdicts/counts/waiver fields listed in section
  5. `policy-remediated-pass` asserts `wasm.verdict == "pass"` and 0 changes.
  `policy-waiver-demo` asserts 5 effective findings, 1 waived with
  `waiver_index == 0`, 0 ignored, no expired waivers.
- Policy report artifacts: `data/policy-strict-vulnerable/policy-report.json`
  (2597 bytes, sha256 `c330d63d95a771843e2fdbb4a1e475889e6a5480f652d6f249235a5e891c1e37`),
  `data/policy-remediated-pass/policy-report.json` (1046 bytes, sha256
  `416981a338e14ec083ca3d1bb5d3477ebf4fcb460662e8464f73fa8ee700edd0`),
  `data/policy-waiver-demo/policy-report.json` (2825 bytes, sha256
  `24cf9209383753d3e97d87cd4c53e9be19aafca7f26b4a45229724e0beccd057`),
  each alongside its `policy.json` config copy.

## 7. Demo artifacts regenerated with 2.0.0

| Artifact | Real values |
| --- | --- |
| `docs/demo/report.json` | `guard scan --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate --format json` → `tool_version: "2.0.0"`, verdict `fail`, 6 findings (4 high, 2 medium), `report_digest` `d14d520d19f149fa9b8fc8511eb1d9416fec38feecf331bb200b37e5272894d2` |
| `docs/demo/receipt.json` | `guard attest` (offline, no `--broadcast`) on the remediated pair → `tool_version: "2.0.0"`, verdict `pass`, `report_digest` `bc300c4e2289f82bbf7192c3468c99bb08d2cffd8d3b8f30fbbaeac7b531fec2`, `wasm_hash` `69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51`, `tool_binary_hash` `759f9f7e46b6221c30e2155eced02730290bf7f70c6cf7d76eb7d2096ecd3fc7` |

`guard verify --receipt docs/demo/receipt.json --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate --wasm contracts/prebuilt/candidate.wasm`
→ 7 `MATCH` lines (`wasm_hash`, `report_digest`, `verdict`, three severity
counts, `tool_version`) and `VERIFIED`, exit 0.

Note: report digests bind `tool_version`; v1 receipts verify with a v1 binary,
not with 2.0.0. Historical v1 evidence is left as recorded.

## 8. E13 — dashboard v2 browser verification

The 10-bundle build was served locally from the real 2.0.0 generator
(`scripts/build-site.py --guard target/release/guard.exe`) on `127.0.0.1:8791`
and driven with headless Google Chrome via Playwright. 146/146 checks passed
with **zero console errors and zero page errors** across every route:

| Area | Checks | What was verified |
| --- | --- | --- |
| home | 11/11 | 10 bundle cards rendered from `data/manifest.json` (`proofgate-dashboard/2`, tool `2.0.0`), counts by kind (7 scan/attestation/wasm + 3 policy), hydrated verdicts |
| filter | 24/24 | search over title/id/summary, kind dropdown lists all 5 kinds, live count, empty-state + Clear filters, hydrated verdicts preserved, no extra fetches (12 → 12) |
| sort | 10/10 | Default / Title A-Z / Kind; hydrated verdicts kept |
| rule-reference | 9/9 | panel starts collapsed, expands to 9 rules with severities matching the v2 catalogue |
| detail | 64/64 | `detail-strict` 16, `detail-waiver` 14, `detail-pass` 9, `detail-tampered` 5, `detail-scan-fail` 8, `detail-scan-pass` 4, `detail-attestation` 3, `detail-wasm` 5 — digests, stats, waived table, wasm diff, SARIF artifact row, verdicts |
| copy | 7/7 | per-command Copy buttons |
| not-found | 1/1 | unknown bundle route shows a clear message |
| defensive | 16/16 | 404 artifact, unknown kind, missing policy config, missing/odd waiver lists do not crash the view |
| mobile | 2/2 | 390×844 viewport, no horizontal overflow |
| overall | 2/2 | zero console errors on all routes |

Fresh 1280-wide full-page screenshots from that real build are committed in
`docs/media/` (the earlier v1 shots `dashboard-home.png` and
`dashboard-tampered.png` were replaced):

| File | Size | Notes |
| --- | --- | --- |
| `docs/media/dashboard-home.png` | 1280×1827, 183,934 bytes | 10 cards, filter toolbar, build info |
| `docs/media/dashboard-scan-sarif.png` | 1280×1740, 153,659 bytes | scan detail with `report.sarif` row |
| `docs/media/dashboard-policy-strict.png` | 1280×2362, 199,277 bytes | strict policy FAIL, 6 findings |
| `docs/media/dashboard-policy-waiver.png` | 1280×2481, 215,457 bytes | waiver applied, 5 effective + 1 waived |
| `docs/media/dashboard-policy-pass.png` | 1280×2123, 173,650 bytes | policy PASS with wasm gate |
| `docs/media/dashboard-tampered.png` | 1280×2391, 198,380 bytes | tampered receipt rejected |

**Guided tour** `docs/tour/dashboard-onboarding.html` was regenerated from
those screenshots and the callout coordinates measured on the real DOM
(`tour-markers.json`), then verified from `file://` in headless Chrome:
**18/18 checks passed** — 10 steps, 6 embedded base64 PNGs (1.52 MB single
file), every step renders its kicker, title, counter, image (1280-wide),
markers and callouts (3, 2, 6, 1, 4, 6, 5, 4, 4, 3), Back/Next buttons,
Left/Right arrow keys and dot navigation work, Next/Back disabled at the ends,
**0 fetch/XHR calls**, exactly one request (the file itself), zero console or
page errors, and no horizontal overflow at 390×844.

## 9. Documentation and tours

Reviewed and committed with v2:

- `README.md` — v2 overview and quick-start.
- `CHANGELOG.md` — new; 2.0.0 entries for E10–E14.
- `docs/FEATURE-GUIDE.md` — full v2 feature inventory (CLI, policy, dashboard,
  action/workflows, releases), including the strengthened policy-fail job.
- `docs/EXTENDING.md` — contributor guide; quoted symbols checked to exist
  (`RULE_CATALOGUE`, `RULE_IDS`, `RULES`, `is_known_rule`, `render`,
  `DigestInput`, `validate_config`, `POLICY_SCHEMA`).
- `docs/tour/onboarding.md` — 15-step CLI/API tour with recorded real
  `guard 2.0.0` outputs.
- `docs/tour/dashboard-onboarding.html` — browser tour (section 8).
- `docs/design/v2-policy-gate.md` — locked v2 contract.

All are valid UTF-8 with balanced code fences; the rule-override digest
`086f008521e3b6ba29a0c605de96a04a153a1debbdbc6156453379438c6dcb90` and the
BOM-rejection (exit 2) behaviour quoted in the docs were re-run against the
2.0.0 binary.

## 10. CI, release and deployment evidence

All GitHub-hosted runs below are real workflow runs of `Soro-merge/proofgate`
from 2026-12-22 (UTC) on commit
`8735efcdefc9b362f93fa0157bbfc209d17a2e54` / tag `v2.0.0`.

| Workflow / run | Trigger | Result | Notes |
| --- | --- | --- | --- |
| `ci` 51153462948 | push `main` | success | fmt, clippy, workspace tests, contract build, policy + SARIF smoke checks, dashboard build, offline demo |
| `Proofgate Dashboard` 51153463211 | push `main` | success | jobs: Build read-only dashboard, Deploy to GitHub Pages |
| `Proofgate Demo` 51153462968 attempt 1 | push `main` | 7/8 jobs success, 1 failed | only `Composite Action (download release binary)` failed: the then-latest release was `v1.1.0-hardening`, a v1 `guard` that exits 2 on the v2 SARIF step (`Proofgate: unexpected guard SARIF exit code 2`) |
| `release` 51153877528 | tag `v2.0.0` | success | jobs: CLI (linux-x86_64, windows-x86_64, macos-x86_64, macos-aarch64), Prebuilt contract wasms |
| `ci` 51153877464 | tag `v2.0.0` | success | tag push also runs CI |
| `Proofgate Demo` 51153462968 attempt 2 | rerun failed job after release | success | all 8 jobs success; the rerun log shows `Proofgate SARIF written: report.sarif (exit 0)` and `Composite action downloaded a verified Linux release binary (v2.0.0) and passed` (asserts SARIF 2.1.0, driver 2.0.0, 0 results) |

**Release `v2.0.0`** (`https://github.com/Soro-merge/proofgate/releases/tag/v2.0.0`):
published 2026-12-22T19:50:39Z, `releases/latest` is `v2.0.0` (draft false,
prerelease false), 12 assets:

- `guard-linux-x86_64` (879,184 bytes) + `.sha256`
- `guard-macos-aarch64` (688,192 bytes) + `.sha256`
- `guard-macos-x86_64` (755,144 bytes) + `.sha256`
- `guard-windows-x86_64.exe` (689,152 bytes) + `.sha256`
- `candidate.wasm` (2,471 bytes), `guarded.wasm` (2,587 bytes), `registry.wasm` (4,332 bytes)
- `SHA256SUMS.txt` (240 bytes)

**Live site** (`https://soro-merge.github.io/proofgate/`):

- `GET /` -> HTTP 200; `GET /data/manifest.json` -> HTTP 200.
- Manifest: `schema_version: "proofgate-dashboard/2"`, `tool_version: "2.0.0"`,
  `source_commit: "8735efcdefc9b362f93fa0157bbfc209d17a2e54"`,
  `guard_binary_sha256: "7e804a08..."` (the Linux binary built on the Pages
  runner; expected to differ from the local Windows binary `759f9f7e...`).
- 10 bundles: `vulnerable-fixture`, `remediated-fixture`,
  `remediated-attestation`, `tampered-receipt`, `wasm-registry-upgrade`,
  `wasm-guarded-doc-only`, `wasm-registry-downgrade`, `policy-strict-vulnerable`,
  `policy-remediated-pass`, `policy-waiver-demo`.
- Live artifact hashes match the local build for outputs that do not embed the
  binary hash: `data/vulnerable-fixture/report.sarif` 12,023 bytes sha256
  `b51f80897a3859448a7f53a751f2acbf7a08563b8258ddc7dd8347763532dc8a`;
  `data/policy-strict-vulnerable/policy-report.json` 2,597 bytes sha256
  `c330d63d95a771843e2fdbb4a1e475889e6a5480f652d6f249235a5e891c1e37`;
  `data/policy-remediated-pass/policy-report.json` 1,046 bytes sha256
  `416981a338e14ec083ca3d1bb5d3477ebf4fcb460662e8464f73fa8ee700edd0`;
  `data/policy-waiver-demo/policy-report.json` 2,825 bytes sha256
  `24cf9209383753d3e97d87cd4c53e9be19aafca7f26b4a45229724e0beccd057`;
  policy digests `ef17f7e1...` (strict, fail) and `beb200d0...` (pass) match.
  `data/remediated-attestation/receipt.json` (1,126 bytes, sha256
  `c9d51be384dc118de086a429d2ad8080fc9dd7cccbedb500b992fb2a4416d55d`)
  records `tool_version: "2.0.0"`, `verdict: "pass"`, `report_digest
  bc300c4e...` and `tool_binary_hash 7e804a08...` (the Linux build).

**Transient failure, not hidden:** the first `Proofgate Demo` run failed one
job because the v2 action downloaded the latest release binary, which at that
moment was still `v1.1.0-hardening` (no SARIF support). That job tests the
published release binary, so it can only pass once a v2 release exists. CI and
the other 7 jobs passed on the first push; `v2.0.0` was tagged from the same
commit after CI green, the release workflow succeeded, and re-running only the
failed job passed against the v2.0.0 binary. No code or workflow change was
needed.

## 11. Limits and things not claimed

- **No mainnet** and no claim of external adoption; E7 (external users) and
  E9 (Drips Wave approval) remain externally blocked.
- **Waivers are local/CI policy only.** The on-chain registry still enforces
  quorum + delay on whatever receipt is submitted; waivers do not change the
  contracts.
- **No storage-layout recovery from wasm**; `wasm inspect`/`diff` cover the
  public interface only (see `docs/research/wasm-storage-layout.md`).
- **SARIF is produced, not auto-uploaded.** Callers wire
  `github/codeql-action/upload-sarif` with the action's `sarif-path` output.
- **The E8 narrated demo remains as recorded** (synthetic TTS over real
  outputs); no human screen recording was produced for v2.
- **The v1 `v1.0.0-hackathon` tag, its release assets, the testnet spike
  contracts, `deployments/testnet.json`, the historical field reports and
  media are unchanged.**

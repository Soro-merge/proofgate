# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Release tags carry suffixes (`v1.0.0-hackathon`, `v1.1.0-hardening`); the
`v2.0.0` tag is pushed after CI verification (recorded in
`docs/verification/v2-policy-gate.md`), and `v3.0.0` likewise after CI
(recorded in `docs/verification/v3-project-policy.md`).

## [3.0.0] - 2026-12-24

Project-aware analysis and CI-native policy reporting (design contract:
`docs/design/v3-project-policy.md`, roadmap items E15–E20). Additive over
2.0.0: no on-chain contract, tag, prebuilt wasm or historical evidence changes.

### Added

- **Scanner v3 analysis** (10-rule catalogue): transitive authorisation
  resolution through helper calls across the whole source tree (name-based,
  least fixpoint, conservative on ambiguous names), reachability-aware
  `upgrade-unprotected` (a swap helper is protected when every call path from
  a public entry point passes through an auth-enforcing function;
  unreferenced private swap helpers stay flagged), test-only code exclusion
  (`tests/` directories, `tests.rs`/`test.rs` files, and `#[cfg(test)]` /
  `#[cfg(all(test, ...))]` items blanked out with line numbers preserved;
  `#[cfg(any(test, ...))]` and `#[cfg(not(test))]` remain scanned), and the
  new `entrypoint-type-changed` rule (medium) for same-arity public entry
  points whose normalised parameter types or return type changed. Fixture
  outputs: vulnerable pair still exactly 6 findings (4 high, 2 medium, exit
  1), remediated still 0 (exit 0); new `fixtures/auth-helper` (0 findings,
  exit 0) and `fixtures/type-break` (2 medium `entrypoint-type-changed`,
  exit 0).
- **Policy reporting v3**: `guard policy check --format text|json|sarif|
  markdown` with `--sarif-out <file>` (deterministic policy SARIF 2.1.0:
  20-rule catalogue = 10 scan + 10 wasm rules with stable `ruleIndex`,
  effective findings as results, waived findings as results with
  `suppressions`, ignored findings omitted, wasm changes as results with
  `logicalLocations`, run properties carrying verdict/digest/thresholds/
  counts) and `--summary-out <file>` (GFM Markdown step summary with verdict
  heading, counts table, failures, effective/waived findings tables, wasm
  table and digest). New `guard policy init [--out] [--force]` writes a
  valid starter config (creates parent dirs, refuses overwrite without
  `--force`, exit 2). Config accepts an optional non-empty `$schema` string
  (validated but excluded from `policy_digest`); blank `$schema`, blank
  waiver `function` and unknown fields are rejected with exit 2.
- **Published JSON Schemas**: `schemas/policy.schema.json`,
  `schemas/report.schema.json`, `schemas/policy-report.schema.json`,
  `schemas/receipt.schema.json` (JSON Schema 2020-12, strict
  `additionalProperties: false`) plus `scripts/validate-schemas.py`, which
  validates every schema with the real `jsonschema` package (Draft 2020-12)
  against the committed examples/demo artifacts and, with `--data-dir`,
  every artifact in a built dashboard data directory.
- **Composite action v3**: new outputs `policy-sarif-path` and
  `policy-summary-path`; the policy step runs `guard policy check` with
  `--sarif-out policy-report.sarif --summary-out policy-summary.md`,
  appends the summary to `$GITHUB_STEP_SUMMARY` when set, and uploads
  `policy-report.sarif` + `policy-summary.md` alongside
  `policy-report.json` in the `<artifact-name>-policy` artifact.
  `ci.yml` adds schema validation and smoke checks for auth-helper,
  type-break, policy SARIF/summary and `policy init`; `proofgate-demo.yml`
  asserts the new outputs and artifact files; `pages.yml` triggers on
  `schemas/**`.
- **Dashboard v3**: manifest schema `proofgate-dashboard/3` with **13 real
  bundles** (the 10 existing plus `scan-auth-helper`,
  `scan-entrypoint-type-changed` and `policy-entrypoint-type-changed`);
  policy bundles also carry `policy-report.sarif` (label "Policy SARIF
  2.1.0") and `policy-summary.md` (label "Policy summary (Markdown)");
  `schemas/` is published at `<out>/schemas/`. The frontend accepts manifest
  `/3`, lists all 10 scan rules in the rule reference and adds the two new
  artifact role labels. Regenerated self-contained tour with 11 steps and 7
  embedded screenshots.
- **Docs and demo**: `docs/FEATURE-GUIDE.md`, `docs/EXTENDING.md`,
  `docs/tour/onboarding.md` and `docs/demo/{report,receipt}.json` recorded
  from guard 3.0.0; verification evidence in
  `docs/verification/v3-project-policy.md`.

### Changed

- CLI version is now **3.0.0**. Report digests bind `tool_version`, so v2
  receipts verify with a v2 binary, not with v3 — intended and documented.
- `guard scan` `upgrade-unprotected`/`auth-removed`/`auth-added` now use the
  resolved authorisation booleans (direct or via helpers) instead of only the
  direct body check; the direct-public-upgrade message text is unchanged.
- Contracts, prebuilt wasms, the submitted `v1.0.0-hackathon` tag, testnet
  evidence, DoraHacks submission and historical media are untouched.

### Verification status

- Local: cargo test -p guard -> 70 tests pass; cargo fmt --all -- --check and
  cargo clippy -p guard --all-targets -- -D warnings clean (2026-12-24).
  Real CLI outputs for every command above are recorded in
  `docs/tour/onboarding.md` and `docs/verification/v3-project-policy.md`.
- CI and GitHub-hosted runs: see `docs/verification/v3-project-policy.md`
  for run IDs (ci, Proofgate Demo, Pages and the v3.0.0 release).

## [2.0.0] - 2026-12-22

Policy-as-code and CI-native gate (design contract:
`docs/design/v2-policy-gate.md`, roadmap items E10–E14), plus the
post-1.1.0-hardening features that ship in this release.

### Added

- **Scanner v2 rules** (9 rules total): `storage-key-type-changed` (high — a
  `DataKey` variant present in both trees changed payload shape/type),
  `auth-added` (medium — an entry point gained `require_auth`),
  `entrypoint-visibility-changed` (medium — a public entry point is no longer
  `pub`). Existing fixture outputs are unchanged: the vulnerable pair still
  yields exactly 6 findings (4 high, 2 medium, exit 1) and the remediated pair
  0 findings (exit 0).
- **SARIF 2.1.0 output**: `guard scan --format sarif` prints and
  `--sarif-out <file>` writes a deterministic SARIF 2.1.0 document —
  `https://json.schemastore.org/sarif-2.1.0.json` schema, driver
  `Proofgate guard <version>`, the full 9-rule catalogue in fixed order,
  results with `ruleId`/`ruleIndex`/`level`/`message`/physical locations/
  `partialFingerprints["proofgateFindingId/v1"]`, severity mapping
  high→error / medium→warning / low→note, sorted by `(rule, file, line, id)`,
  no timestamps or absolute paths. Not auto-uploaded to GitHub code scanning;
  the caller wires `github/codeql-action/upload-sarif`.
- **Policy as code**: `guard policy check --config <proofgate.json> …`
  evaluates schema `proofgate-policy/1` — `fail_on` threshold (default
  `high`), per-rule `off`/severity overrides, waivers with a mandatory
  `reason` and optional `function`/`line`/`expires` (expired waivers are
  reported, never silently applied), and an optional wasm interface gate with
  its own `wasm.fail_on`. `--baseline-wasm`/`--candidate-wasm` must be paired.
  `--today YYYY-MM-DD` (default current UTC date) makes waiver evaluation
  reproducible. Report schema `proofgate-policy-report/1` with counts,
  effective/waived/ignored findings, `unused_waivers`, `expired_waivers`,
  human-readable `failures`, and a deterministic `policy_digest` that
  excludes `evaluated_on`. Exit codes 0 pass / 1 fail / 2 usage, IO or config
  error; invalid configs (unknown fields, bad schema/severity/date, missing
  reason, unknown rule, unpaired wasm paths) are rejected with a clear
  message, never a panic.
- **Policy examples**: `examples/policy/strict.json` (fail_on medium, wasm
  fail_on high) and `examples/policy/waiver-demo.json` (one expiring waiver
  with a mandatory reason).
- **Composite action v2** (`.github/actions/proofgate`): new inputs `config`,
  `baseline-wasm`, `candidate-wasm`; new outputs `sarif-path`,
  `policy-verdict`, `policy-digest`, `policy-report-path`, `policy-exit-code`;
  always produces `report.sarif` (uploaded with `report.json`); uploads the
  policy report as `<artifact-name>-policy`; enforces the policy verdict
  (exit 1 on fail); passing only one wasm input fails with a clear error.
- **Workflows**: `ci.yml` adds policy-gate and SARIF smoke checks (asserting
  exit codes, verdicts, counts, SARIF structure) and runs the dashboard
  generator; `proofgate-demo.yml` adds two composite-action jobs (policy pass
  + SARIF, policy fail); `pages.yml` triggers now include
  `examples/policy/**`.
- **Dashboard v2**: manifest schema `proofgate-dashboard/2` with **10 real
  bundles** (the 7 existing plus `policy-strict-vulnerable`,
  `policy-remediated-pass`, `policy-waiver-demo`; scan bundles also carry
  `report.sarif`). Frontend adds home search (title/id/summary), kind filter,
  sort (default/title/kind), a live "Showing N of M" count with empty state
  and Clear filters, a collapsible 9-rule reference, copy-command buttons,
  human artifact role labels (incl. SARIF 2.1.0, Policy report/config), and
  full policy detail views (verdict, thresholds, counts, why-it-failed,
  effective findings, waived table with reason/expiry, ignored, expired/unused
  waivers, wasm diff, digests). Still static and read-only: CSP
  `default-src 'self'`, no backend, no write endpoints.
- **Post-1.1.0 features shipping in this release**: deployment presets and a
  live 60-ledger testnet delay proof (E3); `contracts/registry-timelock` with
  timelocked 2-of-3 attester rotation, proven on testnet (E4);
  `guard wasm inspect` / `guard wasm diff` public-interface tooling plus the
  honest storage-layout research note (E5); the read-only hosted dashboard and
  its verification (E6); the 92 s TTS-narrated demo built from real recorded
  outputs (E8).

### Changed

- CLI version is now **2.0.0**. Report digests bind `tool_version`, so v1
  receipts verify with a v1 binary, not with v2 — intended and documented.
- `guard scan --out` keeps writing the JSON report independent of `--format`;
  `--format sarif` prints the document and `--sarif-out` writes it.
- Docs updated from the shipped build: `README.md`, `docs/FEATURE-GUIDE.md`,
  `docs/EXTENDING.md`, `docs/tour/onboarding.md` (recorded guard 2.0.0
  outputs), and this changelog. The v2 design contract lives at
  `docs/design/v2-policy-gate.md`.
- **Contracts and prebuilt wasms are unchanged** in v2; the submitted
  `v1.0.0-hackathon` tag, testnet evidence and historical media are untouched.

### Fixed

- Unknown `--format` values now exit `2` with a clear message for `scan`,
  `wasm inspect` and `wasm diff` (and `policy check`) instead of silently
  falling back to text.

### Verification status

- Local: cargo test -p guard -> 52 tests pass; cargo clippy --workspace --all-targets -- -D warnings and cargo fmt --all -- --check clean (2026-12-22). Real CLI outputs for every command above are recorded in docs/tour/onboarding.md.
- CI and GitHub-hosted runs: ci 51153462948 (main) and 51153877464 (tag) passed; Proofgate Dashboard 51153463211 built and deployed 10 bundles; Proofgate Demo 51153462968 passed all 8 jobs on attempt 2 (attempt 1 failed only the download-release-binary job, which ran against the then-latest v1 binary before v2.0.0 existed).
- release run 51153877528 published v2.0.0 on 2026-12-22 with 12 assets (now latest).
- Full evidence, dashboard browser/tour verification and live-site checks are in docs/verification/v2-policy-gate.md.

## [1.1.0-hardening] - 2026-12-19

### Added

- **E1 parser hardening**: semicolon-terminated trait method declarations
  (e.g. `fn upgrade();` inside a `trait`) are handled correctly; doc-comment
  code fences no longer break parsing (the OpenZeppelin
  `packages/contract-utils/src/upgradeable/mod.rs` pinned scan now completes
  and reports one true-positive high finding in OZ's own auth-less low-level
  `upgrade` helper).
- **E2 macOS release smoke tests**: the release workflow runs the built
  macOS binaries on their native runners (`--version` plus remediated/vulnerable
  scan exit-code checks) before packaging.
- Hardening CI evidence recorded (`docs/verification/e1-e2-hardening.md`).

### Changed

- Recorded the verified DoraHacks submission and the final clean-clone run
  with the downloaded Windows release binary.
- Added the feature guide, guided tour and CI/release verification evidence
  (`docs/FEATURE-GUIDE.md`, `docs/tour/onboarding.md`,
  `docs/verification/ci-and-release.md`).

## [1.0.0-hackathon] - 2026-12-18

Initial release.

### Added

- **On-chain policy contracts**: attestation registry (2-of-3 quorum over an
  immutable three-key allowlist; the guarded contract's admin can never
  attest for itself) and the guarded contract (admin auth + quorum + review
  delay gate before `update_current_contract`).
- **`guard` CLI**: `scan` (6 source-level rules: `upgrade-unprotected`,
  `auth-removed`, `storage-key-drift`, `entrypoint-removed`,
  `entrypoint-signature-changed`, `enum-variant-drift`), `attest` (offline
  receipt binding wasm hash, report digest, verdict, severity counts, tool
  version; optional `--broadcast` via the Stellar CLI) and `verify` (recomputes
  every receipt field from source + wasm).
- **Composite GitHub action** (`.github/actions/proofgate`): scan with a
  downloaded-and-checksummed or local binary, workflow annotations, optional
  offline attestation, artifact upload and verdict enforcement.
- **Release workflow**: Linux x86_64, macOS Intel, macOS Apple Silicon and
  Windows x86_64 CLI binaries with `.sha256` files, plus the three prebuilt
  contract wasms and `SHA256SUMS.txt` (12 assets on the tag).
- **Live testnet evidence**: registry and guarded contract deployments, three
  attestation transactions, a successful quorum+delay gated upgrade, and a
  reproducer for the refused unattested upgrade.
- **Docs and demo**: one-command offline replay demo (`scripts/demo.sh` /
  `demo.ps1`), static demo report page (`docs/demo`), feature guide, guided
  tour, judging evidence map and submission draft.

### Known issues at this tag (fixed in 1.1.0-hardening)

- The source parser rejected semicolon-terminated trait declarations and was
  tripped by doc-comment code fences in some real-world trees (OpenZeppelin).
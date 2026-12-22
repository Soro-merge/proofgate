# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Release tags carry suffixes (`v1.0.0-hackathon`, `v1.1.0-hardening`); the
`v2.0.0` tag is pushed after CI verification (recorded in
`docs/verification/v2-policy-gate.md`).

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
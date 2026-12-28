# Proofgate roadmap — living plan and audit trail

Updated 2026-12-28. This is the living roadmap for the repository: every item
has an owner artifact, a verification (command or observation) and a status
(`DONE`, `PARTIAL`, `NOT DONE`, `BROKEN`, or `BLOCKED` on an external party).
An item is ticked `DONE` only when its real output exists in the repository or
in a linked GitHub run. The Stellar Hacks submission record and the frozen v1
evidence are not modified by this file.

Submission context: Stellar Hacks: Full Orbit, DoraHacks Build 55387 (submitted
2026-12-18), deadline 2026-12-29 20:00 UTC.

## Shipped phases

| Phase | Scope | Owner artifacts | Verification | Status |
| --- | --- | --- | --- | --- |
| P1 (v1.0.0-hackathon, 2026-12-18) | Diff scanner, attestation receipt, 2-of-3 quorum + delay contracts, testnet deployment, composite action, release | contracts, crates, `.github/`, `docs/evidence/testnet.md`, tag `v1.0.0-hackathon` | `docs/verification/e1-e2-hardening.md`, `e3-testnet-delay-proof.md`, `e4-attester-rotation-proof.md`, `e6-dashboard.md`, `ci-and-release.md`; on-chain IDs and tx hashes in `deployments/testnet.json` | DONE (frozen v1 record) |
| P2 (v2.0.0, 2026-12-22) | Policy-as-code gate (`guard policy`), 8-rule catalogue, scan SARIF 2.1.0, timelocked attester rotation registry | `crates/guard/src/{policy,sarif,scan}.rs`, `examples/policy/`, tag `v2.0.0` | `docs/verification/v2-policy-gate.md`; release `v2.0.0` | DONE (frozen v2 record) |
| P3 (v3.0.0, 2026-12-24) | Project-aware scanner (10 rules: helper auth, reachability, test exclusion, `entrypoint-type-changed`), policy SARIF + Markdown summary, `guard policy init`, optional `$schema`, 4 published JSON Schemas + validator, action v3 outputs, dashboard v3 (13 bundles), 7 screenshots, HTML tour | `crates/guard/src/`, `schemas/`, `scripts/{build-site.py,validate-schemas.py}`, `site/`, `.github/`, docs, tag `v3.0.0` | `docs/verification/v3-project-policy.md` (local digests + §10 run IDs: `ci` 51632363857, Demo 51632363801 attempt 2, Pages 51632363924, release 51633569544 with 12 assets; final docs `ci` 51640935547, Demo 51640935512); `cargo test --workspace` 96 passed | DONE |

## P4 — Judge-gap hardening (opened 2026-12-25 after the blind-judge audit)

A fresh blind judge (no chat history) scored the repo **86.0 / 100** — Working
product 28/30, Innovation 21.5/25, Market fit 19/25, Code quality 17.5/20 —
with benchmark `Trustless-Work/Trustless-Work-Smart-Escrow`. The judge
independently reproduced `cargo test --workspace` (96 passed at audit time;
114 after G10), clippy/fmt,
schema validation, the live dashboard (13 bundles), the v3.0.0 release binary,
4 testnet transactions on Horizon and 68 GitHub Actions runs. Verdict BLOCK
(<97). Each gap below became a numbered roadmap item; statuses reflect only
what is actually verified on disk.

| ID | Gap (points) | Plan | Owner artifact | Verification | Status |
| --- | --- | --- | --- | --- | --- |
| G1 | README quick-start pointed at the archived `v1.0.0-hackathon` binary (guard 0.1.0) (−1.0) | Point quick-start at `releases/latest` (`v3.0.0`), require `guard 3.0.0`, make both demo scripts abort on older binaries | `README.md`, `scripts/demo.sh`, `scripts/demo.ps1` | `bash scripts/demo.sh` and `scripts/demo.ps1` pass with `guard 3.0.0` (exit 0); with a 0.1.0 binary in `bin/` they print the v3 requirement and exit 2 | DONE (2026-12-25) |
| G2 | DoraHacks Build 55387 page and several docs still described v1 (−1.0) | Archive-banner the v1 docs; refresh `docs/verification/README.md` index; append a dated v3.0.0 addendum to `docs/submission.md` for the owner to paste into DoraHacks | `docs/judging-evidence.md`, `docs/verification/ci-and-release.md`, `docs/verification/README.md`, `docs/submission.md`, `docs/verification/dorahacks-submission.md` | `python scripts/check-doc-links.py`; repo docs now point to v3 evidence | PARTIAL — repo docs DONE; the DoraHacks page itself is owner-only (no credentials) |
| G3 | Scanner is a heuristic source parser (no AST / path-sensitive analysis) (−1.5) | Next wave: parse with a real Rust AST (e.g. `syn`), resolve module paths and types, path-sensitive `require_auth` analysis; wasm storage-key checks | planned design doc (not started) | — | NOT DONE (next wave; out of the 2026-12-29 window) |
| G4 | No real-world corpus / precision evidence for guard 3.0.0 (−1.0) | Run `guard 3.0.0` over real public Soroban repos with a reproducible script and label every finding TP/FP/UNCLEAR | `scripts/corpus-scan-v3.py`, `docs/field-reports/real-scans-v3.md`, `docs/field-reports/real-scans-v3-results.json` (raw per-repo tool output, 20 entries) | Scan runs 2026-12-25; full rerun with base-vs-base control scans 2026-12-27 (guard 3.0.0, `e31dab2c…`): 20 pinned pairs, 18 scanned, 2 exit-2 parse failures (D-Indexer byte literal `b'{'`; QuickLendX malformed `bid.rs` at that commit) recorded as failures, not clean. 242 findings (19 high, 223 medium): 21 TP (6 high, 15 medium; all intentional upstream breaking changes verified against both refs; alternatives disclosed: 18 TP / 224 FP strict-location, 36 TP / 206 FP loose) / 221 FP (91.3%; 154 same-name pairing + 2 whole-tree heuristic + 50 moved/renamed code + 15 real-helper misattribution) / 0 UNCLEAR. 156 findings reproduce on base-vs-base control scans (all FP). 6 repos clean. Raw results committed; `python scripts/check-doc-links.py` → 101 links, 0 broken in 32 files | DONE (2026-12-27) — report + raw evidence + harness in commit `e3571a9`; corrected totals and evidence reference in the follow-up batch; CI run 52048644351 and Demo run 52048644291 green on `e3571a9` |
| G5 | Registry/guarded contracts are a spike, not hardened (−1.0) | Per-key persistent receipts, separate receipt cap / supersede for failed attestations, bind `contract_id -> admin` in the registry, redeploy guarded against `registry-timelock`; new contract tests | `contracts/` (next wave) | — | NOT DONE (touches frozen prebuilt wasms/deployment; post-deadline work) |
| G6 | Zero external traction (−2.0) | Onboard real design partners/pilots and publish their outputs; mainnet deployment | external | — | BLOCKED (external; not fabricable) |
| G7 | Attester trust / incentive model unanswered (−1.5) | Publish a threat model: assets, actors, what the contracts enforce, attester selection/runbook, funding options, key-compromise rotation path | `docs/threat-model.md` | 220-line doc; `python scripts/check-doc-links.py` resolves its 12 relative links; code-verified findings: caller-supplied `admin_id` in registry, receipt slots consumed by `pass=false`, rotation authority == quorum authority (2-of-3), no receipt getter/events | DONE (2026-12-25; proposed runbook and fixes are labelled PLANNED) |
| G8 | No distribution / business model (−1.5) | Document distribution routes and funding/pricing options as plans (no invented adoption) | `docs/positioning.md` §3–§4 | Distribution routes + funding/pricing options written as plans; zero users/funding stated honestly; links verified by `scripts/check-doc-links.py` | DONE (2026-12-25; plans only, nothing claimed as built) |
| G9 | No competitive positioning (−1.0) | Positioning table vs audits, multisig+timelock, source linters, generic SAST; what Proofgate does NOT do; "why now" | `docs/positioning.md` §1–§2, "why now" | Comparison table with honest `verify current capabilities` caveat for named third-party tools; README links it | DONE (2026-12-25) |
| G10 | `main.rs` had 0 direct tests; CLI exit codes only tested in CI shell; no parser fuzz/property tests (−1.0) | Add black-box CLI integration tests (`crates/guard/tests/cli.rs`); property/fuzz tests and module split remain next wave | `crates/guard/tests/cli.rs` (18 tests) | `cargo test -p guard` → 88 passed (70 unit + 18 CLI); `cargo test --workspace` → **114 passed, 0 failed**; `cargo fmt --all -- --check` exit 0; `cargo clippy -p guard --all-targets -- -D warnings` clean | DONE for CLI tests (2026-12-25); fuzz/property + module split NOT DONE (next wave) |
| G11 | Doc drift, no living ROADMAP, no doc link check (−0.75) | Add this `ROADMAP.md`; archive-banner v1 docs; add offline local-link checker + CI step | `ROADMAP.md`, `docs/verification/README.md`, `scripts/check-doc-links.py`, `.github/workflows/ci.yml` | `python scripts/check-doc-links.py` → 101 checked, 0 broken in 32 files (95 at `e3571a9`); CI run 52048644351 on `e3571a9` includes the new step "check local documentation links" (success) and Demo run 52048644291 is green (8/8) | DONE (2026-12-27) |
| G12 | No third-party security audit; no receipt-map growth/rent tests (−0.75) | Apply for audit credits/funding (e.g. SCF), publish findings and fixes; add storage-size/fee tests and a migration note | external + next wave | — | BLOCKED (external audit) / NOT DONE (storage tests, next wave) |
| G13 | Corpus report (G4) exposed scanner precision defects on large diffs: 221/242 FP from same-name function mispairing (154), unresolved file moves/renames (50), whole-repo heuristics on unchanged files (2), real-helper misattribution (15); brace matcher fails on byte/char literals `b'{'` (−, next-wave defect) | Pair functions by AST context/impl block instead of bare name; resolve `pub use` re-exports and file renames; scope diff findings to changed files (or label unchanged); skip/skip-label test,fuzz,unused paths; make the parser ignore brace characters inside char/byte/string literals; add regression tests per pattern from section 2/7 of `real-scans-v3.md` (raw findings in `real-scans-v3-results.json`) | next-wave code change (not started) | planned: rerun `python scripts/corpus-scan-v3.py` on the same 20 pinned pairs and compare against the 21 TP / 221 FP baseline in `docs/field-reports/real-scans-v3.md` | NOT DONE (next wave; out of the 2026-12-29 window) |

## Known limits that are not defects (honest scope)

- Testnet only; the dashboard is a static read-only showcase (no wallet, no
  backend, no write endpoints); on-chain attestation is an offline receipt.
- macOS binaries are built and published by CI runners but were not executed on
  a local macOS machine.
- External adoption is 0 (stars/forks/watchers) as of 2026-12-25; nothing here
  claims otherwise.
- The DoraHacks Build 55387 page text is managed by the owner account; the repo
  contains a dated addendum ready to paste (`docs/submission.md`).

## Audit trail — P4 commit

- `e3571a98fbe289bfbbda8b626e1be6bb33fa65ce` (2026-12-27) — P4 changes
  (20 files: 11 modified, 9 added). Local verification before push:
  `cargo test --workspace` 114 passed / 0 failed (70 guard unit + 18 CLI +
  2 + 3 + 21), `cargo fmt --all -- --check` exit 0,
  `cargo clippy -p guard --all-targets -- -D warnings` exit 0,
  `python scripts/validate-schemas.py` 8 files / 4 schemas / 0 errors,
  `python scripts/check-doc-links.py` 95 checked / 0 broken (P4 baseline;
  101 in the reconciliation batch below),
  `bash scripts/demo.sh` exit 0, `scripts/demo.ps1` exit 0.
- GitHub Actions on `e3571a9` (push): `ci` run
  [52048644351](https://github.com/Soro-merge/proofgate/actions/runs/52048644351)
  success (all steps including "check local documentation links" and both demo
  variants); `Proofgate Demo` run
  [52048644291](https://github.com/Soro-merge/proofgate/actions/runs/52048644291)
  success (8/8 composite-action checks).
- No CLI, schema, contract, prebuilt wasm, release asset or frozen evidence
  file was changed by P4; `guard 3.0.0` and the `v3.0.0` release stay as they
  were.

## Audit trail — P4 reconciliation batch (2026-12-28)

- `aa21fbd2122cd178209b8109f18775521e5fc7f6` — 8 modified files:
  `README.md`, `ROADMAP.md`, `CHANGELOG.md`, `crates/guard/tests/cli.rs`,
  `docs/field-reports/real-scans-v3.md`, `docs/submission.md`,
  `scripts/check-doc-links.py`, `scripts/corpus-scan-v3.py`. Adopts the
  regenerated corpus report (21 TP / 221 FP, 91.3% FP; alternatives and
  108-vs-107 `.rs` note disclosed), repairs report links, aligns G4/G11/G13
  and CHANGELOG totals, makes the harness date dynamic with `--evidence-out`
  documented, pins `--today 2026-12-23` in the policy-check CLI test, fixes the
  composite-action ref and adds the corpus-scan note to `docs/submission.md`.
- Local verification before push: `cargo test --workspace` 114 passed / 0
  failed (70 guard unit + 18 CLI + 2 + 3 + 21),
  `cargo fmt --all -- --check` exit 0,
  `cargo clippy --workspace --all-targets -- -D warnings` exit 0,
  `python scripts/validate-schemas.py` 8 files / 4 schemas / 0 errors,
  `python scripts/check-doc-links.py` 101 checked / 0 broken in 32 files,
  `C:\Program Files\Git\bin\bash.exe scripts/demo.sh` exit 0,
  `scripts/demo.ps1` exit 0.
- GitHub Actions on `aa21fbd` (push): `ci` run
  [52287476445](https://github.com/Soro-merge/proofgate/actions/runs/52287476445)
  success; `Proofgate Demo` run
  [52287476339](https://github.com/Soro-merge/proofgate/actions/runs/52287476339)
  success (8/8).
- Fresh blind judges on P4 snapshots scored **90.5/100 BLOCK** on `31c8d05`,
  **89/100 BLOCK** pre-reconciliation, **86.5/100 BLOCK** mid-reconciliation,
  and **90.5/100 BLOCK** on committed `32a9dd5` (29 / 22.5 / 19.5 / 19.5;
  remaining gaps G3/G13 heuristic scanner, G5 contracts, G6 traction, G12 audit
  and next-wave tests, not documentation). No CLI, schema, contract, prebuilt
  wasm, release asset or frozen evidence changed; version stays 3.0.0.
- Audit record `32a9dd5523370e89d32396c0561e7b17063f98dd` (`ROADMAP.md` only):
  `ci` run
  [52287918338](https://github.com/Soro-merge/proofgate/actions/runs/52287918338)
  and `Proofgate Demo` run
  [52287918197](https://github.com/Soro-merge/proofgate/actions/runs/52287918197)
  success.
- Date-nit fix `e61e11111f16ccadc7f9fc69d3f0e436511a318c` (`ROADMAP.md` updated
  to 2026-12-28; `docs/field-reports/real-scans-v3.md` notes totals reconciled
  2026-12-28): doc links 101 checked / 0 broken in 32 files, schemas 8 files /
  4 schemas / 0 errors; `ci` run
  [52403597732](https://github.com/Soro-merge/proofgate/actions/runs/52403597732)
  and `Proofgate Demo` run
  [52403597662](https://github.com/Soro-merge/proofgate/actions/runs/52403597662)
  success.

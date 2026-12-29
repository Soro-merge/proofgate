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
| G3 | Scanner is a heuristic source parser (no AST / path-sensitive analysis) (−1.5) | Next wave: parse with a real Rust AST (e.g. `syn`), resolve module paths and types, path-sensitive `require_auth` analysis; wasm storage-key checks | `docs/design/v4-ast-analysis.md` + shipped P5/P6 pragmatic G13 subset (literal-aware sanitise, unchanged-file scoping, impl-block-aware pairing, crate-scoped move resolution, `#[contractimpl]` entrypoint gating) | design doc link-checked; subset verified by **169 workspace tests executed / 135 unique** (`55635d6`) + fixture-digest identity + v5 corpus (26 findings, 26 TP / 0 FP); `syn` AST pass remains next wave | PARTIAL (2026-12-29: design + text-heuristic subset shipped incl. P6 next wave; `syn` AST/module-path/path-sensitive pass still next wave) |
| G4 | No real-world corpus / precision evidence for guard 3.0.0 (−1.0) | Run `guard 3.0.0` over real public Soroban repos with a reproducible script and label every finding TP/FP/UNCLEAR | `scripts/corpus-scan-v3.py`, `docs/field-reports/real-scans-v3.md`, `docs/field-reports/real-scans-v3-results.json` (raw per-repo tool output, 20 entries) | Scan runs 2026-12-25; full rerun with base-vs-base control scans 2026-12-27 (guard 3.0.0, `e31dab2c…`): 20 pinned pairs, 18 scanned, 2 exit-2 parse failures (D-Indexer byte literal `b'{'`; QuickLendX malformed `bid.rs` at that commit) recorded as failures, not clean. 242 findings (19 high, 223 medium): 21 TP (6 high, 15 medium; all intentional upstream breaking changes verified against both refs; alternatives disclosed: 18 TP / 224 FP strict-location, 36 TP / 206 FP loose) / 221 FP (91.3%; 154 same-name pairing + 2 whole-tree heuristic + 50 moved/renamed code + 15 real-helper misattribution) / 0 UNCLEAR. 156 findings reproduce on base-vs-base control scans (all FP). 6 repos clean. Raw results committed; `python scripts/check-doc-links.py` → 101 links, 0 broken in 32 files | DONE (2026-12-27) — report + raw evidence + harness in commit `e3571a9`; corrected totals and evidence reference in the follow-up batch; CI run 52048644351 and Demo run 52048644291 green on `e3571a9`; later reruns tracked in G13: v4 95 findings / 21 TP / 74 FP, v5 26 findings / 26 TP / 0 FP |
| G5 | Registry/guarded contracts are a spike, not hardened (−1.0) | Per-key persistent receipts, separate receipt cap / supersede for failed attestations, bind `contract_id -> admin` in the registry, redeploy guarded against `registry-timelock`; new contract tests | `docs/design/v5-registry-hardening.md` (PLANNED, line-cited; P5.7) + current-behaviour pinned by the P5.6 characterization tests | design doc link-checked; no contract source/prebuilt wasm changed (frozen record); behavior changes deferred — they would desync deployed/testnet wasm and force a redeploy | PARTIAL (2026-12-29: design + characterization DONE; implementation is post-freeze work) |
| G6 | Zero external traction (−2.0) | Onboard real design partners/pilots and publish their outputs; mainnet deployment | external | — | BLOCKED (external; not fabricable) |
| G7 | Attester trust / incentive model unanswered (−1.5) | Publish a threat model: assets, actors, what the contracts enforce, attester selection/runbook, funding options, key-compromise rotation path | `docs/threat-model.md` | 220-line doc; `python scripts/check-doc-links.py` resolves its 12 relative links; code-verified findings: caller-supplied `admin_id` in registry, receipt slots consumed by `pass=false`, rotation authority == quorum authority (2-of-3), no receipt getter/events | DONE (2026-12-25; proposed runbook and fixes are labelled PLANNED) |
| G8 | No distribution / business model (−1.5) | Document distribution routes and funding/pricing options as plans (no invented adoption) | `docs/positioning.md` §3–§4 | Distribution routes + funding/pricing options written as plans; zero users/funding stated honestly; links verified by `scripts/check-doc-links.py` | DONE (2026-12-25; plans only, nothing claimed as built) |
| G9 | No competitive positioning (−1.0) | Positioning table vs audits, multisig+timelock, source linters, generic SAST; what Proofgate does NOT do; "why now" | `docs/positioning.md` §1–§2, "why now" | Comparison table with honest `verify current capabilities` caveat for named third-party tools; README links it | DONE (2026-12-25) |
| G10 | `main.rs` had 0 direct tests; CLI exit codes only tested in CI shell; no parser fuzz/property tests (−1.0) | Add black-box CLI integration tests (`crates/guard/tests/cli.rs`); property/fuzz tests and module split remain next wave | `crates/guard/tests/cli.rs` (18 tests), `crates/guard/tests/parser_props.rs` (P5.5 + P6) | `cargo test -p guard` → 141 cases executed, **107 unique** (78 unit + 18 CLI + 11 property; `parser_props.rs` re-runs the 34 scan/report module unit tests via `#[path]` include, 45 cases); `cargo test --workspace` → **169 passed, 0 failed** executed, 135 unique; `cargo fmt --all -- --check` exit 0; `cargo clippy --workspace --all-targets -- -D warnings` clean | DONE for CLI + deterministic property tests (2026-12-29; P6 added 5 scan unit tests + 1 property test in `55635d6`); `cargo-fuzz` harness (nightly) and module split NOT DONE (next wave) |
| G11 | Doc drift, no living ROADMAP, no doc link check (−0.75) | Add this `ROADMAP.md`; archive-banner v1 docs; add offline local-link checker + CI step | `ROADMAP.md`, `docs/verification/README.md`, `scripts/check-doc-links.py`, `.github/workflows/ci.yml` | `python scripts/check-doc-links.py` → 101 checked, 0 broken in 32 files (95 at `e3571a9`); CI run 52048644351 on `e3571a9` includes the new step "check local documentation links" (success) and Demo run 52048644291 is green (8/8) | DONE (2026-12-27) |
| G12 | No third-party security audit; no receipt-map growth/rent tests (−0.75) | Apply for audit credits/funding (e.g. SCF), publish findings and fixes; add storage-size/fee tests and a migration note | `contracts/registry-timelock/src/test.rs` (2 G12 characterization tests), `docs/research/registry-storage-growth.md` (P5.6) | `cargo test -p registry-timelock` 23/23; existing snapshots unchanged; rent caveats stated (not verified on-chain); design: `docs/design/v5-registry-hardening.md` | PARTIAL (2026-12-29: storage-growth tests + migration note DONE; external audit BLOCKED) |
| G13 | Corpus report (G4) exposed scanner precision defects on large diffs: 221/242 FP from same-name function mispairing (154), unresolved file moves/renames (50), whole-repo heuristics on unchanged files (2), real-helper misattribution (15); brace matcher fails on byte/char literals `b'{'` (next-wave defect) | Shipped subset (P5.1–P5.5 in `4903ee7`) + next wave (P6.1–P6.4 in `55635d6`): literal-aware sanitise; unchanged-file scoping via sha256 hashes; impl-block-aware function pairing; crate-scoped move resolution with whole-tree fallback for crate renames; `#[contractimpl]` entrypoint gating; `fuzz`/`benches` exclusion; regression + property tests. Remaining: `syn` AST pass, module-path/`pub use` resolution, per-file parse recovery, path-sensitive `require_auth` | `crates/guard/src/scan.rs`, `crates/guard/tests/parser_props.rs`, regression tests in `mod tests` | workspace **169 passed / 0 failed**, 135 unique; fmt/clippy clean; vulnerable-fixture digest byte-identical (`a4c68303...`); corpus v5 evidence: `docs/field-reports/real-scans-v5.md` + `real-scans-v5-results.json` (**26 findings, 26 TP / 0 FP**, precision 22.1% -> 100%, control 0; all v4 FPs gone, 2 Reflector TPs restored, Blend/dapp/soroswap trait-impl entrypoints now correctly located; 2026-12-29) | PARTIAL (2026-12-29: P5+P6 shipped in code; corpus 242 -> 95 -> 26 findings, 221 -> 74 -> 0 FP; 59 same-name, 15 helper and 2 Reflector FN defects fixed, crate-scoped moves keep tradehub rename resolved; remaining `syn` AST pass, `pub use`/module-path resolution, per-file parse recovery (QuickLendX exit 2), path-sensitive `require_auth`) |

## P5 — Scanner precision wave and next-wave design artifacts (opened 2026-12-29)

Owner grant 2026-12-29: implement the remaining code-side gaps. Frozen v1/v2/v3
evidence, prebuilt wasms, deployments, releases and the `3.0.0` version string
stay untouched; no new release.

| ID | Item | Owner artifact | Verification | Status |
| --- | --- | --- | --- | --- |
| P5.1 | G13.1 literal-aware `sanitise` (char/byte/raw literals, lifetimes preserved, newline-count preservation incl. unclosed block comments and line continuations) + regression tests | `crates/guard/src/scan.rs`, `crates/guard/tests/parser_props.rs` | `cargo test -p guard --test parser_props` **39/39**; the 3 previously-failing sanitise property tests pass; D-Indexer `b'{'` class no longer aborts (v4 rerun confirms D-Indexer scans: 2 TP) | DONE (2026-12-29; corpus re-verification P5.10) |
| P5.2 | G13.2 unchanged-file scoping (sha256 `content_hash` in `SourceFile`; diff rules and `upgrade-unprotected` skipped for unchanged files when a baseline exists) | `crates/guard/src/scan.rs` | `unchanged_files_are_skipped_and_self_scan_is_clean`: identical self-scan tree yields 0 findings (even for a vulnerable unchanged file); changed file still reports | DONE (2026-12-29; corpus re-verification P5.10) |
| P5.3 | G13.4 tree-wide move/rename resolution before `entrypoint-removed` (`candidate_has_signature`) | `crates/guard/src/scan.rs` | `moved_entry_points_are_resolved_tree_wide`: identical signature suppressed in both branches; changed signature still reported | DONE (2026-12-29; corpus re-verification P5.10) |
| P5.4 | G13.5 skip `fuzz`/`benches` components (not `examples`) | `crates/guard/src/scan.rs` | exclusion test extended: `fuzz/arbitrary.rs` + `benches/bench.rs` excluded, `examples/example.rs` scanned (`files_scanned` 1→2) | DONE (2026-12-29) |
| P5.5 | G10 deterministic property tests (no new deps; LCG; never-panic, newline-preservation, idempotence, literal/raw-string invariants) | `crates/guard/tests/parser_props.rs` | 10 property tests + compiled-in `scan`/`report` unit tests: **39 passed / 0 failed** (10 unique; 29 re-run the module unit tests via the `#[path]` include) | DONE (2026-12-29) |
| P5.6 | G12 receipt-growth + failed-slot characterization tests and migration/rent research note | `contracts/registry-timelock/src/test.rs`, `docs/research/registry-storage-growth.md`, 2 new snapshots | `cargo test -p registry-timelock` **23/23**; existing snapshots unchanged; workspace **158 passed / 0 failed**; links 155/0 | DONE (2026-12-29) |
| P5.7 | G5 registry-hardening design (stored-admin binding, failed-receipt cap, rotation authority, getters/events; PLANNED only — behavior changes would desync frozen deployed/prebuilt wasm) | `docs/design/v5-registry-hardening.md` | link-checked; no contract source changed | DONE (design) |
| P5.8 | G3 AST-pass design + shipped G13 subset mapping (PLANNED) | `docs/design/v4-ast-analysis.md` | link-checked; G3 stays PARTIAL until `syn` pass exists | DONE (design) |
| P5.9 | Submission addendum refreshed for the owner's DoraHacks paste | `docs/submission.md` | owner pastes text into Build 55387 (owner-only) | PARTIAL (repo side done; live page owner-only) |
| P5.10 | v4 corpus rerun vs the 21 TP / 221 FP baseline (new evidence file only; v3 evidence frozen) | `docs/field-reports/real-scans-v4-results.json` + `real-scans-v4.md` | 20 pairs scanned 2026-12-29 (`--jobs 1 --self-scan`): 19 valid, 1 exit-2 (QuickLendX malformed source); 95 findings, 21 TP / 74 FP (precision 22.1%, was 8.7%); 0 control findings (was 156); D-Indexer now scanned (2 TP); links 164/0; schemas 0 errors; commit `f03caa2` | DONE (2026-12-29; QuickLendX failure recorded as malformed source, not a scanner defect) |

## P6 — G13 next wave: impl-block pairing, crate-scoped moves, contractimpl gating (opened 2026-12-29)

Same owner grant and freeze rules as P5 (version stays `3.0.0`, no new release,
frozen v1/v2/v3/v4 evidence untouched; the v5 rerun writes new evidence files only).

| ID | Item | Owner artifact | Verification | Status |
| --- | --- | --- | --- | --- |
| P6.1 | Impl-block-aware pairing (`FnInfo.impl_target` / `in_contractimpl` / `is_trait_impl`; `extract_impls`, `normalise_impl_target`; `pair_candidate` prefers the same impl target) | `crates/guard/src/scan.rs` | `same_name_functions_in_different_impl_blocks_do_not_mispair`; `impl_target_keys_never_panic_and_separate_trait_from_inherent`; corpus v5 OpenZeppelin 59 same-name FPs -> 0 | DONE (2026-12-29, `55635d6`) |
| P6.2 | Crate-scoped move resolution (`SourceFile.crate_root`, `crate_dirs`, `candidate_has_signature` searches the owning crate when it still exists; whole-tree fallback when the crate manifest is gone) | `crates/guard/src/scan.rs` | `move_resolution_is_scoped_to_the_same_crate`; `crate_rename_still_resolves_moved_entry_points`; corpus v5 restores 2 Reflector TPs, tradehub stays 0 | DONE (2026-12-29, `55635d6`) |
| P6.3 | `#[contractimpl]` entrypoint gating (`is_entry_point`; inherent `pub` + trait-impl methods without `pub`; `__constructor` excluded; legacy `pub fn` fallback when no contractimpl exists) | `crates/guard/src/scan.rs` | `contractimpl_gating_excludes_helpers_from_entrypoint_rules`; `contractimpl_trait_method_without_pub_is_an_entrypoint`; corpus v5 removes 15 helper FPs, 4 Reflector `cost.rs`, 2 Pactwright, 2 dapp helpers and 1 `create_share_token`; reports Blend 2, dapp 3 and relocated soroswap trait-impl TPs | DONE (2026-12-29, `55635d6`) |
| P6.4 | Local gates on `55635d6` | `crates/guard/src/scan.rs`, `crates/guard/tests/parser_props.rs` | `cargo test --workspace` **169 passed / 0 failed** (135 unique; guard 141 executed / 107 unique: 78 unit + 18 CLI + 45 parser_props = 11 property + 34 re-run module tests); `cargo fmt --all -- --check` exit 0; `cargo clippy --workspace --all-targets -- -D warnings` exit 0; vulnerable-fixture digest `a4c68303...` unchanged; links 166/0; schemas 8 files / 4 schemas / 0 errors | DONE (2026-12-29) |
| P6.5 | v5 corpus rerun (new evidence files only; v3/v4 frozen) | `docs/field-reports/real-scans-v5.md`, `real-scans-v5-results.json` | 20 pairs, 19 valid / 1 exit-2 (QuickLendX malformed source); **26 findings, 26 TP / 0 FP** (precision 100%, was 22.1%), 0 control findings; guard SHA-256 `5e9527b5...`; report + evidence JSON committed | DONE (2026-12-29) |
| P6.6 | Docs refresh: design statuses, README test counts/report link, CHANGELOG, submission addendum, ROADMAP G3/G4/G10/G13 | `docs/design/v4-ast-analysis.md`, `README.md`, `CHANGELOG.md`, `docs/submission.md`, `ROADMAP.md` | link check and schema validator green; no frozen file modified (diff reviewed) | DONE (2026-12-29, `de38f4f`; its frozen-index edit reverted in `db4047a`, doc-accuracy fixes in `db4047a`) |
| P6.7 | GitHub Actions verification of the pushed docs/evidence commit | `.github/workflows/` | `ci` run 52512606042 success; `Proofgate Demo` run 52512605873 success (8/8) on `de38f4f` | DONE (2026-12-29) |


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

## Audit trail - P5 scanner-precision wave (2026-12-29)

- Owner grant 2026-12-29: implement remaining code-side gaps. Frozen v1/v2/v3
  evidence, prebuilt wasms, deployments, releases and version `3.0.0` unchanged.
- Batch commit `4903ee7` (12 files, +4706/-40): literal-aware `sanitise`,
  unchanged-file scoping, tree-wide move resolution, `fuzz`/`benches` exclusion,
  regression + property tests, G12 characterization tests, G3/G5 design docs,
  G12 storage-growth research note, submission addendum, ROADMAP/README/CHANGELOG.
  Local gates: `cargo test --workspace` **158 passed, 0 failed**; `cargo fmt
  --all -- --check` exit 0; `cargo clippy --workspace --all-targets -- -D
  warnings` exit 0; `python scripts/validate-schemas.py` 8 files / 4 schemas / 0
  errors; vulnerable-fixture digest byte-identical.
- Corpus v4 rerun (2026-12-29, `--jobs 1 --self-scan`, guard SHA-256
  `c7ba8614...`): 20 pinned pairs, 19 valid / 1 exit-2 (QuickLendX malformed
  source), **95 findings: 21 TP / 74 FP** (was 242 / 21 / 221; precision 8.7% ->
  22.1%), 0 base-vs-base control findings (was 156), D-Indexer now scanned (2
  TP). Remaining: 59 same-name FPs in changed files, 15 helper-misattribution
  FPs, 2 Reflector false negatives from tree-wide suppression (documented in
  `docs/field-reports/real-scans-v4.md` section 8).
- Evidence commit `f03caa2` (`docs/field-reports/real-scans-v4.md` +
  `real-scans-v4-results.json`); roadmap/changelog update `b20cb21` (then-HEAD; audit record `6f85383`).
  Doc links 164 checked / 0 broken in 36 files; schemas 8 files / 4 schemas / 0
  errors.
- GitHub Actions on `b20cb21` (push): `ci` run
  [52436543929](https://github.com/Soro-merge/proofgate/actions/runs/52436543929)
  success; `Proofgate Demo` run
  [52436543880](https://github.com/Soro-merge/proofgate/actions/runs/52436543880)
  success.
- Fresh blind judge on `6f85383` (2026-12-29): **84.5/100 BLOCK** (WP 26.5 / Inn 22 / MF 19 / CQ 17).
  Its doc-accuracy findings (guard/workspace test double-count via the `#[path]` include, stale
  design-doc status, `submission.md` "being written", README missing the v4 report) are fixed in the
  docs-accuracy commit that follows this audit record; scanner/contract/market gaps remain open below.
- Remaining gaps (honest): G13 next wave (impl-block-aware pairing, `pub use`/
  module-path resolution, helper-misattribution gating), G3 full `syn` AST pass,
  G5 behavior hardening (frozen wasm; design only), G2 live DoraHacks paste
  (owner-only), G6 external traction and G12 external audit (external). `DONE.md`
  / `ORBIT_PROJECT_COMPLETE` remain unwritten.

## Audit trail - G13 next wave (2026-12-29)

- Code commit `55635d6` (2 files, +651/-29): impl-block-aware pairing, crate-scoped
  move resolution with whole-tree crate-rename fallback, `#[contractimpl]`
  entrypoint gating, module doc, 5 scan regression tests + 1 parser property test
  extension. Local gates: `cargo test --workspace` **169 passed / 0 failed**
  (135 unique; guard 141/107: 78 unit + 18 CLI + 45 parser_props = 11 property +
  34 re-run module tests); `cargo fmt --all -- --check` exit 0; `cargo clippy
  --workspace --all-targets -- -D warnings` exit 0; vulnerable-fixture digest
  `a4c68303...` unchanged; links 166/0; schemas 8 files / 4 schemas / 0 errors.
- v5 corpus rerun (2026-12-29, `--jobs 1 --self-scan`, guard release build SHA-256
  `5e9527b55aa5f4e03be1ea1c2f8f6f659b01853167a198f5e48bc12ea0582c9f`): 20 pinned
  pairs, 19 valid / 1 exit-2 (QuickLendX malformed source), **26 findings, 26 TP /
  0 FP** (6 high / 20 medium; precision 22.1% -> 100%), 0 base-vs-base control
  findings. All v4 FPs gone (59 same-name, 15 helper), 2 Reflector Beam TPs
  restored, Blend (2) / soroban-example-dapp (3) / soroswap (1) trait-impl
  entrypoints now correctly located, 1 real soroban-examples `transfer`
  type-change TP added, tradehub crate rename still resolves (0 findings).
- Evidence/docs commit `de38f4f` (9 files, +1636/-59):
  `docs/field-reports/real-scans-v5.md` + `real-scans-v5-results.json`, ROADMAP
  G3/G4/G10/G13 + P6, CHANGELOG, README, FEATURE-GUIDE, design statuses,
  submission addendum (it also edited the `docs/verification/README.md` index,
  which is inside the frozen `docs/verification/` directory; that edit was
  reverted in `db4047a`). Doc links 186 checked / 0 broken in 37 files; schemas
  8 files / 4 schemas / 0 errors. Frozen v1/v2/v3/v4 evidence, `bin/guard.exe`,
  prebuilt wasms, deployments and version `3.0.0` untouched.
- Blind-judge audit of `d8832c3` (report-only, 2026-12-29): **88.0 / 100,
  BLOCK** (Working product 28.0 / Innovation 22.0 / Market fit 19.5 / Code
  quality 18.5), up from 84.5 / 100 on `6f85383`; all evidence claims (169/135
  tests, v5 26 findings 26 TP / 0 FP, digests, SHAs, schemas, links, CI runs)
  reproduced. Three doc-accuracy defects were fixed in `db4047a`: the v5
  Reflector paragraph mis-attributed the `PriceOracleContractBase::version` FP
  to v4 (it was a v3 FP, already absent from v4), and the CHANGELOG/P6 helper-FP
  split said "Reflector cost/version 5" (the 15 helper FPs are 6 OZ governor + 2
  Pactwright + 4 Reflector `cost.rs` + 2 dapp + 1 soroban-examples). `db4047a`
  also reverted the `docs/verification/README.md` edit so `git diff a9f1716..HEAD
  -- docs/verification/` is empty; doc links now 184 checked / 0 broken in 37
  files; schemas 8 files / 4 schemas / 0 errors; `proofgate/` tree clean.
- GitHub Actions on `db4047a` (fix commit): `ci` run
  [52513793382](https://github.com/Soro-merge/proofgate/actions/runs/52513793382)
  success (all steps); `Proofgate Demo` run
  [52513793254](https://github.com/Soro-merge/proofgate/actions/runs/52513793254)
  success (8/8 jobs).
- GitHub Actions on `de38f4f` (push): `ci` run
  [52512606042](https://github.com/Soro-merge/proofgate/actions/runs/52512606042)
  success (all steps, including doc-link check and both demo variants);
  `Proofgate Demo` run
  [52512605873](https://github.com/Soro-merge/proofgate/actions/runs/52512605873)
  success (8/8 jobs).
- Remaining gaps (honest): G3 full `syn` AST pass, module-path / `pub use`
  resolution, per-file parse recovery (QuickLendX still exit 2), path-sensitive
  `require_auth`, wasm storage-key diff, `parse_warnings` schema/version bump;
  G5 behavior hardening (frozen wasm; design only); G2 live DoraHacks paste
  (owner-only); G6 external traction and G12 external audit (external). `DONE.md`
  / `ORBIT_PROJECT_COMPLETE` remain unwritten.


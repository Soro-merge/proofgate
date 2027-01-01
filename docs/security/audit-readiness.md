# Proofgate external audit readiness pack (G12)

Status date: **2027-01-01** (originally assembled 2026-12-29; refreshed for
G5 build/testnet status, the 2027-01-01 workspace test run, and the corpus
zero-finding audit).

> **2027-01-01 update:** the G5 hardened contracts (`contracts/registry-hardened`,
> `contracts/guarded-v2`) now exist, pass 56 contract tests (45 + 11), and are
> deployed to Stellar **testnet** with a live quorum + delay + upgrade proof
> ([testnet-v3.md](../evidence/testnet-v3.md), `deployments/testnet-v3.json`).
> The 11 zero-finding corpus pairs were audited: 9 true negatives, 2 false
> negatives ([corpus-zero-finding-audit.md](../verification/corpus-zero-finding-audit.md)).
> Current workspace tests: **238 passed, 0 failed** (2027-01-01). The frozen
> v1/v2 crates and artifacts remain unchanged. No external audit exists.

> **Status: no third-party security audit has been performed.** No auditor has
> reviewed the contracts, CLI, composite action, schemas or dashboard, and no
> audit has been booked, quoted or funded. External audit is **BLOCKED** on an
> external provider, funding and owner action (ROADMAP G12). **This document is
> preparation only — it is not an audit report, not a security assessment, and
> not a claim that the code is safe.**

In-repo G12 work that is done: two storage-growth / failed-slot
characterisation tests in [contracts/registry-timelock/src/test.rs](../../contracts/registry-timelock/src/test.rs)
and the research/migration note
[registry-storage-growth.md](../research/registry-storage-growth.md). The
behaviour is unchanged and the external audit remains open.

## 1. Purpose and what exists today

| Item | State (2026-12-29) |
| --- | --- |
| External audit | **Not performed.** No auditor engaged, no quote, no funding, no report. |
| Internal self-review | Documented below (section 6) from repo tests, CI and testnet records; **not independent**. |
| Storage-growth tests + migration note | DONE (P5.6): `cargo test -p registry-timelock` 23/23; existing snapshots unchanged. |
| Audit funding / application | None submitted. Draft template with placeholders only (section 5.4). |
| Current `main` commit at pack date | `8364b514099cf87c464d15f50256f0e1ce329ff2` (branch base `docs/g6-g12-readiness`). |
| `v3.0.0` tag commit | `82235d9f1618b22c31e6f532dc97abd7b5a0b76a`. |
| Network | Stellar **testnet only**; no mainnet deployment. |

This pack lets the owner send one folder link to a prospective auditor, grant
program or design partner.

## 2. Audit scope and assets

Recommended scope for a first engagement: the `guard` CLI, the frozen Soroban
contracts and prebuilt wasms, the JSON Schemas / validator, the CI and release
workflows, and the scripts that generate evidence. The dashboard is static
read-only (lower priority). Mainnet operations, key custody, the Stellar
network/host/toolchain and GitHub are out of scope.

| Asset | Where in the repository | Version / freeze state | Notes for the auditor |
| --- | --- | --- | --- |
| `guard` CLI: scanner | [crates/guard/src/scan.rs](../../crates/guard/src/scan.rs), [main.rs](../../crates/guard/src/main.rs) | Version string `3.0.0`. Release tag `v3.0.0` (`82235d9`); post-release scanner refinements on `main` (`4903ee7`, `55635d6`) keep the same version string | 10 source-level upgrade-hazard rules; mostly a text heuristic with partial `syn` AST extraction (no path-sensitive auth, no per-file parse recovery). Pin the commit audited. |
| `guard` policy gate, policy SARIF, Markdown summary | [crates/guard/src/policy.rs](../../crates/guard/src/policy.rs), [sarif.rs](../../crates/guard/src/sarif.rs), [report.rs](../../crates/guard/src/report.rs) | Same as above | Config validation (`proofgate-policy/1`), deterministic `policy_digest` excluding `evaluated_on` and `$schema`, waiver expiry, rule overrides. |
| `guard` wasm tools | [crates/guard/src/wasm.rs](../../crates/guard/src/wasm.rs) | Unchanged since v2.0.0 | `wasm inspect` / `wasm diff` decode `contractspecv0`/metadata; public interface only. |
| `guard` attest / verify and chain call | [crates/guard/src/chain.rs](../../crates/guard/src/chain.rs) | Unchanged since v3.0.0 release (CLI passes `--admin_id`) | Offline receipt by default; `--broadcast` invokes Stellar CLI and registry `attest`. |
| CLI black-box and property tests | [crates/guard/tests/cli.rs](../../crates/guard/tests/cli.rs), [parser_props.rs](../../crates/guard/tests/parser_props.rs) | As of 2027-01-01 (`5f14c72` + docs update) | 81 unit + 19 CLI + 54 parser_props guard tests; workspace total **238 passed, 0 failed** (contracts 84). No `cargo-fuzz` harness (NOT DONE). |
| JSON Schemas + validator | [schemas/policy.schema.json](../../schemas/policy.schema.json), `report`, `policy-report`, `receipt` schemas; [scripts/validate-schemas.py](../../scripts/validate-schemas.py) | v3.0.0 | Strict Draft 2020-12, `additionalProperties: false`. |
| Registry v1 contract | [contracts/registry/src/lib.rs](../../contracts/registry/src/lib.rs), [test.rs](../../contracts/registry/src/test.rs); prebuilt [registry.wasm](../../contracts/prebuilt/registry.wasm) | **Frozen** v1; unchanged since `v1.0.0-hackathon` | 3 immutable attesters, 2-of-3 quorum, `admin_id` supplied by caller. Deployed on testnet. |
| Registry v2 with rotation | [contracts/registry-timelock/src/lib.rs](../../contracts/registry-timelock/src/lib.rs), [test.rs](../../contracts/registry-timelock/src/test.rs); prebuilt [registry-timelock.wasm](../../contracts/prebuilt/registry-timelock.wasm) | **Frozen** v2.0.0; no source or wasm change since; 23 tests incl. 2 G12 characterisation tests | Same gate plus timelocked 2-of-3 rotation. Deployed on testnet (E4 proof). |
| Guarded contract | [contracts/guarded/src/lib.rs](../../contracts/guarded/src/lib.rs), [test.rs](../../contracts/guarded/src/test.rs); prebuilt [guarded.wasm](../../contracts/prebuilt/guarded.wasm) | **Frozen** v1; unchanged | `upgrade()` = admin auth + registry `upgrade_allowed` + review delay → `update_current_contract`. |
| Candidate v2 artifact | [contracts/candidate/src/lib.rs](../../contracts/candidate/src/lib.rs); prebuilt [candidate.wasm](../../contracts/prebuilt/candidate.wasm) | **Frozen** artifact | Demo candidate upgrade; interface identical to guarded (docs differ). |
| Hardened contracts (G5) | [contracts/registry-hardened](../../contracts/registry-hardened/src/lib.rs), [contracts/guarded-v2](../../contracts/guarded-v2/src/lib.rs), prebuilt [prebuilt-v3](../../contracts/prebuilt-v3); design [v5-registry-hardening.md](../design/v5-registry-hardening.md) | **Built and deployed to testnet 2026-12-31** (not in `v3.0.0` release): registry-hardened `CDINC6JF6JAIAAQDXIPTX3XGVSJ7CCFAJLYLVXXKY3XA4JIINWCKL3RM`, guarded-v2 proof `CBL24H4M...` / active `CBFV3DBE...`; 45 + 11 tests | Bound stored admin via `upgrade_allowed_for`, separate guardian rotation authority, passing-only receipt cap, receipt getters/events, minimum delay, per-key persistent receipts. Evidence: [testnet-v3.md](../evidence/testnet-v3.md), [testnet-v3.json](../../deployments/testnet-v3.json). Not independently audited. |
| Scripts / harnesses | [scripts/corpus-scan-v3.py](../../scripts/corpus-scan-v3.py), [scripts/build-site.py](../../scripts/build-site.py), [scripts/validate-schemas.py](../../scripts/validate-schemas.py), [scripts/check-doc-links.py](../../scripts/check-doc-links.py), [scripts/demo.sh](../../scripts/demo.sh), [scripts/demo.ps1](../../scripts/demo.ps1), [scripts/reproduce-blocked-upgrade.ps1](../../scripts/reproduce-blocked-upgrade.ps1) | As of `8364b51` | Evidence generators; not security boundaries, but audit any claim they produce. |
| CI, release, signing | [.github/workflows/ci.yml](../../.github/workflows/ci.yml), [proofgate-demo.yml](../../.github/workflows/proofgate-demo.yml), [pages.yml](../../.github/workflows/pages.yml), [release.yml](../../.github/workflows/release.yml), [.github/actions/proofgate/action.yml](../../.github/actions/proofgate/action.yml) | v3.0.0 | SHA-256 checksum files only; no GPG/cosign/Sigstore signature, no build provenance attestation; actions referenced by tag, not commit SHA. |
| Static dashboard | `site/` frontend, generated by `scripts/build-site.py` | v3.0.0 | Read-only, static, no backend, no wallet, no writes, CSP set. |

Explicitly **out of scope** (see [threat-model.md](../threat-model.md) §6):
formal verification, fuzzing, symbolic execution, business-logic/economic
review, key custody and recovery, the Soroban host/SDK/`rustc`/Cargo/GitHub,
privacy of source sent to CI, legal/regulatory treatment of attestations,
mainnet deployment and operations.

## 3. Known findings and production readiness

Everything below is visible in the repository. Unless marked otherwise, these
items remain **unfixed in the frozen v1/v2 contracts** that are part of the
`v3.0.0` release and original testnet proofs; the new G5 hardened contracts
(`contracts/registry-hardened`, `contracts/guarded-v2`, testnet-deployed
2026-12-31) implement the corresponding design directions listed in the table.
The audit should confirm, refute or reprioritise them; nothing here is a
finding by an external auditor.

### 3.1 Threat-model gaps (contracts)

Source: [threat-model.md](../threat-model.md) §3 items 1–7, §5 table rows 1–10.

| ID | Item | Where | Status | Direction / shipped status |
| --- | --- | --- | --- | --- |
| G5-1 / TM1 | `admin_id` is caller-supplied; stored `DataKey::Admin` is never read by either registry | registry v1 `attest`/`passing_count`/`upgrade_allowed`; registry v2 `attest`, `propose_rotation`, `approve_rotation`, `apply_rotation`, `passing_count`, `upgrade_allowed` | **Fixed in the G5 hardened crates** (`registry-hardened` / `guarded-v2`, testnet-deployed 2026-12-31: stored admin is bound and read via `upgrade_allowed_for` / `admin()`); **frozen v1/v2 crates remain unfixed** and still trust the caller-supplied `admin_id` | Implemented per D1 in [v5-registry-hardening.md](../design/v5-registry-hardening.md); evidence [testnet-v3.md](../evidence/testnet-v3.md) |
| G5-2 / TM2 | Rotation authority equals quorum authority (2-of-3); no stake, slashing, fraud proof or veto | both registries; rotation in `registry-timelock` | **Fixed in the G5 hardened crate** (`registry-hardened` adds a separate 2-of-3 guardian rotation authority); **frozen v2 `registry-timelock` remains unfixed** (quorum = rotation authority, timelock visibility only) | Implemented per D3; evidence [testnet-v3.md](../evidence/testnet-v3.md) |
| TM3 | Re-proposal griefing: a new proposal replaces the pending one and resets approvals | `registry-timelock` `propose_rotation`; test `re_proposal_resets_approvals` | **UNFIXED** | D3 anti-griefing rule or proposal bond |
| TM4 | Guarded constructor accepts `delay_ledgers = 0` or `1`; `MinQuorum = 2` is hardcoded | `contracts/guarded/src/lib.rs` `__constructor` | **Fixed in the G5 hardened crate** (`guarded-v2` enforces a minimum delay and constructor-bounded quorum); **frozen `guarded` remains unfixed**; production preset `17280` is configuration only ([deployments/presets/production.json](../../deployments/presets/production.json)) | Implemented per D5; evidence [testnet-v3.md](../evidence/testnet-v3.md) |
| G5-3 / TM6 | Failed attestations (`pass=false`) consume one of 3 receipt slots and cannot be replaced; after rotation a full list blocks the new attester; only a new wasm hash (rebuild) resets it | `registry` / `registry-timelock` `attest`, `MAX_ATTESTERS = 3` | **Fixed in the G5 hardened crate** (`registry-hardened` caps only passing receipts and allows replacing a failed receipt; passing receipts stay immutable); **frozen v1/v2 crates remain unfixed** (pinned by G12 test, observed live on testnet E4) | Implemented per D2; evidence [testnet-v3.md](../evidence/testnet-v3.md) |
| G5-4 / TM6 | No receipt-contents getter and no events; no on-chain link between receipt JSON and source. On-chain `Receipt` stores only attester, `pass`, `tool_version`, ledger; `report_digest`/`tool_binary_hash` live off-chain | both registries | **Fixed in the G5 hardened crate** (`registry-hardened` adds receipt getters and events); **frozen v1/v2 crates remain unfixed** (no receipt-contents getter or events) | Implemented per D4; evidence [testnet-v3.md](../evidence/testnet-v3.md) |
| TM8 | All receipts for all `(contract_id, wasm_hash)` pairs sit in one instance-storage `Map`, never pruned; every `attest` reads and rewrites the whole map | `registry-timelock` lines 41-42, 93-96, 279-296 (v1 equivalent) | **Fixed in the G5 hardened crate** (`registry-hardened` uses per-key persistent receipt storage with TTL/archival); **frozen v1/v2 instance-storage map remains unfixed**; exact rent/entry-size limits still **not verified on-chain** | Implemented per the storage design; evidence [testnet-v3.md](../evidence/testnet-v3.md), [registry-storage-growth.md](../research/registry-storage-growth.md) |
| TM9 | Policy bypass by editing config: whoever can edit a PR can lower `fail_on`, disable rules or add waivers; `policy_digest` is not bound on-chain | CLI/CI policy only | **UNFIXED** (recommend CODEOWNERS/branch protection; not on-chain policy enforcement) | Future work |
| TM10 | Off-chain receipt mismatch / `admin_id` spoofing; frontends can show a misleading `passing_count` | registry reads trust caller `admin_id` | **Partially addressed in the G5 hardened crate** (`registry-hardened` adds getters/events); **frozen v1/v2 registries remain unfixed** (reads trust caller `admin_id`; guarded path and `guard verify` mitigate) | Read quorum through guarded `registry()`/`admin()`; audit the new getters/events |
| TM7/8 (CI) | Supply-chain trust: release `.sha256` comes from the same release; no independent build provenance; mutable action tags | `.github/workflows/release.yml`, action and workflows | **UNFIXED** (harden by pinning actions by SHA, publishing provenance, least-privilege release accounts) | Planned |

### 3.2 Storage growth and rent caveats (G12)

Source: [registry-storage-growth.md](../research/registry-storage-growth.md).
These are caveats, not fixes; the tests pin current behaviour.

- One instance-storage entry for all pairs: growth is unbounded in the number
  of distinct pairs, never pruned, archived or deleted in v1 or v2.
- Per-pair cap is 3 receipts, but failed receipts consume a slot and still grow
  the map.
- Every `attest` rewrites the whole map: write cost grows with total distinct
  pairs ever attested (write amplification).
- Tests measure snapshot JSON size / key counts only (20 pairs = 83,372-byte
  snapshot; failed-slot test snapshot 18,586 bytes). Snapshot JSON overstates
  storage and is a proxy, not on-chain entry size. `soroban-sdk 29.0.1` exposes
  no per-entry byte-count API in tests.
- Cost figures in the note are XDR wire-shape **estimates** (~84 B per new pair
  + ~60 B per receipt), not host-side accounting.
- **No rent, fee or entry-size measurement was made on testnet or mainnet**;
  exact current Soroban limits were not verified.
- The migration path is a design note only (PLANNED, redeploy required; the
  `storage-key-drift` rule would flag the key change as intended visibility).

### 3.3 Scanner heuristic limits (v5 field report §8)

Source: [real-scans-v5.md](../field-reports/real-scans-v5.md) §8 and
[v4-ast-analysis.md](../design/v4-ast-analysis.md).

1. Still primarily a text heuristic with only partial `syn` AST extraction
   (function/enum extraction with heuristic fallback): macro-generated impls
   and entrypoints and unusual attribute syntax are opaque; module paths and
   `pub use` re-exports are not resolved; path-sensitive `require_auth` is not
   implemented (unwired prototype fields removed in `87815ca`); per-file parse
   recovery is not implemented.
2. `#[contractimpl]` gating falls back to the legacy `pub fn` rule when neither
   tree contains a literal `#[contractimpl]` attribute.
3. Trait-impl methods inside `#[contractimpl]` are assumed to be entrypoints.
4. Crate-rename fallback is tree-wide: a same-signature function in an
   unrelated crate could hide a removal after a crate rename.
5. `storage-key-type-changed` message wording is a heuristic rendering, not a
   decoded on-chain layout.
6. Medium findings pass the standalone scan gate (verdict fails on high only);
   `guard policy init` writes `fail_on: "medium"`, the default policy
   `fail_on` is `high`.
7. Corpus is small: 20 pinned pairs, 8 with findings in v5; the 11 zero-finding
   pairs were manually audited on 2026-01-01: **9 true negatives, 2 false
   negatives** (`Kinlock-Org/kinlock-contracts`, `Stellar-Policy-Pay/contracts`
   — persisted-layout changes outside the `DataKey`-only storage rule; see
   [corpus-zero-finding-audit.md](../verification/corpus-zero-finding-audit.md)).
8. One pair (QuickLendX) has no verdict: its pinned candidate contains a
   syntactically malformed `bid.rs`; `guard` exits `2`. Recorded as a failure,
   not as clean.
9. Corpus classification is source-text + `git diff` reading only; no build,
   test or on-chain verification of upstream repositories.
10. Version string stays `3.0.0` for unreleased `main` refinements; the
    `v3.0.0` release binary is the older build.
11. Malformed input exits `2` with `guard: error: ...`, never a panic (covered
    by tests).

### 3.4 What was fixed (on `main`, unreleased) and what remains

Fixed in `crates/guard/src/scan.rs` on `main` after the `v3.0.0` release
(commits `4903ee7`, `55635d6`; same version string, no new release asset):
literal-aware `sanitise` (fixes the `b'{'` exit-2 class and preserves line
numbers), unchanged-file scoping via sha256, impl-block-aware function pairing,
crate-scoped move resolution with crate-rename fallback, `#[contractimpl]`
entrypoint gating, `fuzz`/`benches` exclusion. Corpus v5 on a local build of
`55635d6`: 26 findings, 26 TP / 0 FP (v4: 95 / 21 / 74; v3 release-era: 242 /
21 / 221).

Still open: `syn` AST pass, module-path/`pub use` resolution, path-sensitive
`require_auth`, per-file parse recovery, wasm storage-key diff,
`parse_warnings` schema/version, `cargo-fuzz` harness, module split; fixing the
two corpus false negatives; external audit of the frozen v1/v2 and new G5
contracts (this pack). G5 design directions are implemented in the testnet
`registry-hardened` / `guarded-v2` contracts (2026-12-31).

Honest scope that is not a defect: testnet only; dashboard static/read-only;
on-chain attestation is an offline receipt unless broadcast; macOS binaries
are built and smoke-tested in CI but were not executed on local macOS hardware;
external adoption is zero.

## 4. Evidence index

All evidence is in-repository and reproducible offline except the corpus scans
(network + git).

| Evidence | Where | Recorded result |
| --- | --- | --- |
| Workspace tests (2027-01-01) | `cargo test --workspace`; [DONE.md](../../DONE.md) | **238 passed, 0 failed** (guard 154 = 81 unit + 19 CLI + 54 parser_props; contracts 84 = registry 3, registry-timelock 23, guarded 2, guarded-v2 11, registry-hardened 45, candidate 0) |
| Workspace tests (historical pack run) | `cargo test --workspace`; [ROADMAP.md](../../ROADMAP.md) P6.4 | 169 passed, 0 failed executed / 135 unique (guard 141/107: 78 unit + 18 CLI + 45 parser_props = 11 property + 34 re-run module tests; contracts 2 guarded + 3 registry + 23 registry-timelock) |
| Format / lint | `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 / clean on `55635d6` and `8364b51` |
| Contract tests | `cargo test -p registry`; `cargo test -p registry-timelock`; `cargo test -p guarded` | 3; 23 (21 + 2 G12 characterisation; existing snapshots unchanged); 2 |
| Fixture determinism | [v3-project-policy.md](../verification/v3-project-policy.md) §3; `guard scan --baseline fixtures/... --candidate fixtures/...` | vulnerable 6 findings (4 high, 2 medium), exit 1, digest `a4c68303470141ed73ca029cacc1299a346d7ca04f58b136c13e5a20a42c5127` (unchanged after scanner wave); remediated 0, digest `554570af687233d8e797b90a5cd0d2496b6612711eaf9f5b6eca9957722849e1`; auth-helper 0; type-break 2 medium; repeated runs byte-identical |
| Policy determinism | [v3-project-policy.md](../verification/v3-project-policy.md) §4 | strict/vulnerable `80e850b1e05a63dbbce05e6d60b6155def0f49990ab465bc993a8b64563d2f2d`; strict/remediated+wasm `0f91c9cb…3e1f`; waiver-demo `0ed30fb0…4f0`; type-break `318b0c7e…6aa`; wasm-downgrade `73a90539…68d`; SARIF/Markdown bytes identical to files |
| Schema validation | `python scripts/validate-schemas.py`; `python scripts/validate-schemas.py --data-dir public/data` | `schemas validated: 8 files, 4 schemas, 0 errors` (repo); `23 files, 4 schemas, 0 errors` on built dashboard data |
| Corpus v3 (release-era, frozen) | [real-scans-v3.md](../field-reports/real-scans-v3.md), [real-scans-v3-results.json](../field-reports/real-scans-v3-results.json) | 20 pairs, 18 valid / 2 exit-2; 242 findings, 21 TP / 221 FP; 156 control findings |
| Corpus v4 (frozen) | [real-scans-v4.md](../field-reports/real-scans-v4.md), [real-scans-v4-results.json](../field-reports/real-scans-v4-results.json) | 20 pairs, 19 valid / 1 exit-2; 95 findings, 21 TP / 74 FP; 0 control findings |
| Corpus v5 (current) | [real-scans-v5.md](../field-reports/real-scans-v5.md), [real-scans-v5-results.json](../field-reports/real-scans-v5-results.json) | 20 pairs, 19 valid / 1 exit-2 (QuickLendX malformed source); 26 findings, 26 TP / 0 FP (6 high, 20 medium); 0 control findings; local build of `55635d6`, guard SHA-256 `5e9527b55aa5f4e03be1ea1c2f8f6f659b01853167a198f5e48bc12ea0582c9f` |
| Storage-growth tests + note | `registry-timelock/src/test.rs` (last two tests), snapshots, [registry-storage-growth.md](../research/registry-storage-growth.md) | `receipts_grow_unboundedly_with_distinct_pairs`; `failed_attestations_consume_slots_and_a_full_list_blocks_the_next_attester`; 23/23; new snapshots 83,372 B and 18,586 B; rent not measured |
| G5 testnet deployment (2026-12-31) | [deployments/testnet-v3.json](../../deployments/testnet-v3.json), [docs/evidence/testnet-v3.md](../evidence/testnet-v3.md) | `registry-hardened` `CDINC6JF…KL3RM`, `guarded-v2` proof `CBL24H4M…XMJNC`, active `CBFV3DBE…XA2YAK`; deploy/attest/upgrade tx hashes recorded; unattested upgrade refused in simulation; 56 contract tests pass |
| Corpus zero-finding audit (2026-01-01) | [corpus-zero-finding-audit.md](../verification/corpus-zero-finding-audit.md) | 11/11 pairs audited: 9 true negatives, 2 false negatives (`Kinlock-Org/kinlock-contracts`, `Stellar-Policy-Pay/contracts`), 0 not audited |
| Frozen v1 testnet record | [deployments/testnet.json](../../deployments/testnet.json), [docs/evidence/testnet.md](../evidence/testnet.md) | Registry `CBEQFVNL…WZX`, guarded `CDUQ4WEW…L26F` (now version 2), candidate wasm hash `69da5c21…ac51`, quorum ledger 6284288, delay 1; deploy/attest/upgrade tx hashes; blocked unattested upgrade fails in simulation |
| E3 delay proof | [deployments/testnet-delay-proof.json](../../deployments/testnet-delay-proof.json), [e3-testnet-delay-proof.md](../verification/e3-testnet-delay-proof.md) | `delay_ledgers = 60`; refused at ledger 6337309, accepted at 6337644 (tx `4ab8dd5f…3d4`) |
| E4 rotation proof | [deployments/testnet-rotation-proof.json](../../deployments/testnet-rotation-proof.json), [e4-attester-rotation-proof.md](../verification/e4-attester-rotation-proof.md) | Registry v2 with rotation delay 30; propose/approve/apply-before-refused/apply-accepted; rotated-out receipts stop counting; "attestation list full" observed |
| CI / release / Pages runs | [v3-project-policy.md](../verification/v3-project-policy.md) §10, [ROADMAP.md](../../ROADMAP.md) audit trails | v3.0.0: `ci` 51632363857 success; `Proofgate Demo` 51632363801 attempt 2 (8/8); Pages 51632363924; `release` 51633569544 (12 assets). Later: `ci` 52512606042 / Demo 52512605873 on `de38f4f`; `ci` 52513793382 / Demo 52513793254 on `db4047a`; both 8/8 where applicable |
| `v3.0.0` release assets | <https://github.com/Soro-merge/proofgate/releases/tag/v3.0.0> | 12 assets: `guard-linux-x86_64`, `guard-macos-aarch64`, `guard-macos-x86_64`, `guard-windows-x86_64.exe` each with `.sha256`, plus `candidate.wasm`, `guarded.wasm`, `registry.wasm`, `SHA256SUMS.txt` |
| Doc link check | `python scripts/check-doc-links.py` | 0 broken links (re-run after this pack is added; see section 7) |
| Tests in `8364b51` | `cargo test --workspace` | Claims in this pack are from recorded runs on `55635d6` and earlier; re-run on the pinned audit commit before engagement |

## 5. Audit readiness checklist and engagement templates

### 5.1 What an auditor needs from the owner

| # | Item | Value / placeholder | Status |
| --- | --- | --- | --- |
| 1 | Repository URL | <https://github.com/Soro-merge/proofgate> | Available |
| 2 | Commit SHA to audit | `[INSERT FULL COMMIT SHA — e.g. current main; candidate 8364b514099cf87c464d15f50256f0e1ce329ff2]` | Owner pins before engagement |
| 3 | Tag / release in scope | `v3.0.0` (`82235d9f1618b22c31e6f532dc97abd7b5a0b76a`) plus `main` diff if both code states are in scope | Owner decides |
| 4 | Toolchain | `rustc`/`cargo` 1.100.1 recorded for v3.0.0; `rust-toolchain.toml` pins `stable` and `wasm32v1-none`; Windows builds used the GNU host toolchain; Python 3.11.9; `jsonschema` 4.26.0; Stellar CLI 30.1.0 | Available |
| 5 | Build/test commands | `cargo test --workspace`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo fmt --all -- --check`; `python scripts/validate-schemas.py`; `python scripts/check-doc-links.py`; `cargo build --release -p guard`; `cargo build --release -p registry -p registry-timelock -p guarded -p candidate --target wasm32v1-none` | Available |
| 6 | Scope document | This file | Available |
| 7 | Design and threat documents | [threat-model.md](../threat-model.md), [v5-registry-hardening.md](../design/v5-registry-hardening.md), [registry-storage-growth.md](../research/registry-storage-growth.md), [v4-ast-analysis.md](../design/v4-ast-analysis.md), [attester-rotation-timelock.md](../design/attester-rotation-timelock.md) | Available |
| 8 | Known findings list | Section 3 | Available |
| 9 | Evidence index | Section 4 | Available |
| 10 | Contact and disclosure channel | `[OWNER NAME / EMAIL / GITHUB HANDLE]`; `[PRIVATE SECURITY CONTACT — to add]` | Owner action |
| 11 | Budget / funding | Placeholders only; no funding, quote or award exists | Owner action |
| 12 | Deliverable expectations | Written report listing findings by severity, affected files/lines, reproduction steps, and a short management summary; state whether the report may be published | Owner to agree with auditor |
| 13 | Rules of engagement | Testnet only; no mainnet actions; no social engineering; no denial-of-service or third-party testing; report privately first | Owner to agree with auditor |

### 5.2 Questions the audit should answer (scope brief)

- Contracts: are the quorum, allowlist, admin-exclusion, timelock and delay
  invariants of `registry`, `registry-timelock` and `guarded` correct under the
  Soroban auth model? Also review the G5 hardened crates `registry-hardened`
  and `guarded-v2` (testnet-deployed 2026-12-31), confirm the severity of any
  remaining G5 defects in section 3.1, and review the migration notes in
  `v5-registry-hardening.md` §7.
- Storage: validate the single instance-storage map growth analysis, write
  amplification and the proposed per-key persistent-storage migration; measure
  rent/entry-size limits on a test network where feasible.
- CLI: parser panic/DoS resistance on hostile or malformed source input
  (property tests show no panic on generated inputs; independent review
  wanted); correctness of the digest canonicalisation (`report_digest`,
  `policy_digest`), waiver expiry semantics, SARIF/Markdown determinism, and
  `guard verify` field recomputation.
- Wasm tools: robustness of `contractspecv0`/metadata decoding and diffing on
  malformed wasm; confirm the documented public-interface-only limitation.
- Supply chain: review `release.yml` (checksums, action pinning, provenance)
  and the composite action (download, checksum verify, no broadcast, SARIF not
  uploaded automatically).
- Receipts and off-chain attestation: confirm what a receipt does and does not
  prove, and whether `guard verify` can be misled.

### 5.3 Budget, funding and provider options (no numbers invented)

| Option | What is needed | Current state |
| --- | --- | --- |
| Ecosystem grant / audit credits (e.g. SCF or a similar program) | Check the current round's rules and eligibility on the programme's own site; complete an application from the template in section 5.4; disclose outcome honestly | **Not applied for.** No award exists |
| Direct paid audit | Request quotes from qualified Soroban/Rust security providers (at least two), record vendor names and amounts only when real, pick scope from section 2 | **Not requested.** No quote exists |
| Community/volunteer review | Post the audit-readiness pack in developer communities and ask for a review or findings; still not a substitute for a funded audit | **Not started** |
| Internal fix-first work | Implement G5 hardening (`registry-hardened`, `guarded-v2`) and `syn` AST scanner phases before paying for an audit on code that is planned to change | G5 hardened contracts **built + testnet-deployed 2026-12-31**; `syn` AST scanner phases remain open |

The owner must fill all `[PLACEHOLDER]` amounts and dates from real quotes or
programme rules; do not publish estimated costs as facts.

### 5.4 SCF application draft (TEMPLATE ONLY — NOT SUBMITTED)

> DRAFT. No application has been submitted. Every bracketed field is a
> placeholder for the owner. Verify current Stellar Community Fund rules,
> forms and eligibility before reusing this text.

```text
Project: Proofgate — open-source pre-upgrade hazard gate and attestation
         primitive for Soroban contracts
Applicant: [OWNER NAME / ENTITY OR INDIVIDUAL]
Contact: [EMAIL / GITHUB / STELLAR ADDRESS IF REQUIRED]
Repository: https://github.com/Soro-merge/proofgate (MIT)
Requested amount: [AMOUNT — fill from current programme rules; not estimated here]
Duration / milestones: [MILESTONE DATES — owner to set]
Category: [CATEGORY AS DEFINED BY THE CURRENT ROUND]

Problem:
Soroban contracts are upgradeable in place. Teams rely on an admin key,
multisig or timelock to decide who may upgrade and when, but nothing
independently checks the artifact. Proofgate adds a repeatable pre-upgrade
hazard scan, a policy gate, a public wasm interface diff, a recomputable
offline receipt, and testnet-proven on-chain quorum + review-delay contracts.

What exists today (2027-01-01):
- MIT repository; guard 3.0.0 CLI (10 scan rules, policy check with
  SARIF/Markdown, wasm inspect/diff, attest/verify); v3.0.0 release with
  binaries for Linux, Windows and macOS and prebuilt wasms; composite action;
  read-only dashboard (238 workspace tests pass on 2027-01-01; G5 hardened contracts registry-hardened and guarded-v2, 56 tests, deployed to Stellar testnet 2026-12-31 with a live quorum + 60-ledger delay + upgrade proof).
- Testnet deployments and proofs: registry + guarded upgrade (blocked
  unattested, allowed after 2-of-3 quorum + delay), 60-ledger delay proof, and
  timelocked attester-rotation proof.
- Evidence in-repo: tests, corpus scans over 20 pinned public Soroban pairs
  (latest 26 findings, 26 TP / 0 FP on a local main build), storage-growth
  characterisation tests and research note.
- Explicitly NOT done: external audit, mainnet deployment, paying users or
  design partners, funded attester set.

What this request funds (all PLANNED; adjust to the real budget):
1. Third-party security audit of guard CLI, frozen contracts, schemas and
   release workflow: [AUDIT BUDGET — from real quote].
2. Fixes for the threat-model gaps listed in docs/security/audit-readiness.md
   (bound admin, failed-receipt cap/replacement, separate rotation authority,
   getters/events, per-key persistent receipt storage, minimum guard delay) and
   a testnet redeploy proof: [ENGINEERING BUDGET / HOURS].
3. Independent attester stipends and a public attester runbook on testnet:
   [STIPEND BUDGET].
4. Maintenance, documentation and pilot support: [MAINTENANCE BUDGET].

Deliverables and evidence:
- Published audit report (or an honest statement that it was not completed).
- New contract version with tests and a testnet proof, plus a migration note.
- Dated field reports from real pilots, published only with consent.
- All code and evidence remain MIT/open in the same repository.

Risks and honesty:
- Audit may find issues; results will be published either way.
- No adoption exists today; pilots are being recruited.
- Attesters are not yet recruited; the runbook is proposed only.
- Funding would be disclosed.

Attestations:
- [OWNER TO CONFIRM NONE OF THE PLANNED WORK WAS PREVIOUSLY FUNDED OR SUBMITTED]
- [OWNER TO ADD ANY REQUIRED DECLARATIONS]
```

## 6. Internal self-review checklist (not independently verified)

Every row is **repo tests and recorded outputs only — not independently
verified**. Test names are in `crates/guard/src/*.rs`, `crates/guard/tests/*.rs`
and `contracts/*/src/test.rs`. Re-run before sending; see section 4.

### 6.1 Scanner rules

| Rule | Existing test coverage | Fixture / corpus evidence | Independent verification |
| --- | --- | --- | --- |
| `upgrade-unprotected` | `scan.rs::unprotected_upgrade_is_flagged`, `reachability_decides_upgrade_unprotected_and_keeps_unreferenced_flagged` | vulnerable fixture (1 high); CLI test `scan_vulnerable_exits_one_and_names_expected_rules` | Not independently verified |
| `auth-removed` | `scan.rs::auth_resolution_through_helpers_and_cfg_test_canaries`, `vulnerable_pair_produces_high_findings_and_stable_digest` | vulnerable fixture (2 high); auth-helper fixture (0) | Not independently verified |
| `auth-added` | `scan.rs::auth_added_flags_new_require_auth_only` | no dedicated public fixture; unit tests only | Not independently verified |
| `storage-key-drift` | `scan.rs::appended_variants_are_compatible_but_reorders_are_drift`, `enums_preserve_variant_order` | vulnerable fixture (1 high); corpus v5 soroban-examples (1 TP) | Not independently verified |
| `storage-key-type-changed` | `scan.rs::storage_key_type_changed_flags_unit_to_tuple_and_type_changes`, `storage_key_type_changed_ignores_formatting_appends_and_other_enums`, `enum_payload_commas_are_not_split_and_shapes_are_normalised` | corpus v5 soroban-examples (5 TP) | Not independently verified |
| `entrypoint-removed` | `scan.rs::moved_entry_points_are_resolved_tree_wide`, `move_resolution_is_scoped_to_the_same_crate`, `contractimpl_gating_excludes_helpers_from_entrypoint_rules`, `contractimpl_trait_method_without_pub_is_an_entry_point` | vulnerable fixture (1 medium); corpus v5 (11 TP) | Not independently verified |
| `entrypoint-visibility-changed` | `scan.rs::entrypoint_visibility_changed_flags_public_to_private` | unit tests only | Not independently verified |
| `entrypoint-signature-changed` | `scan.rs::vulnerable_pair_produces_high_findings_and_stable_digest`; CLI `scan_vulnerable_exits_one_and_names_expected_rules` | vulnerable fixture (1 medium); corpus v5 (4 TP) | Not independently verified |
| `enum-variant-drift` | `scan.rs::enums_preserve_variant_order`, `appended_variants_are_compatible_but_reorders_are_drift` | corpus v5 OpenZeppelin (2 TP) | Not independently verified |
| `entrypoint-type-changed` | `scan.rs::entrypoint_type_changed_flags_param_and_return_type_changes`, `entrypoint_type_changed_respects_arity_visibility_and_whitespace` | fixtures/type-break (2 medium); corpus v5 (3 TP) | Not independently verified |

Cross-cutting parser/suppression checks: `comments_and_strings_do_not_create_false_positives`,
`trait_method_declarations_do_not_require_an_opening_brace`,
`doc_comment_examples_do_not_create_or_hide_functions`,
`nested_attributes_and_multiline_declarations_preserve_following_bodies`,
`unbalanced_braces_are_a_controlled_error_not_a_panic`,
`sanitise_strips_char_byte_and_raw_literals_while_keeping_lifetimes`,
`cfg_test_items_and_test_files_are_excluded_with_lines_preserved`,
`same_name_functions_in_different_impl_blocks_do_not_mispair`;
11 deterministic property tests in `parser_props.rs` (no dependency; never-panic
on arbitrary tokens, newline preservation, idempotence, literal/raw-string
invariants, impl-target key separation). **Not independently verified; no
`cargo-fuzz` harness.**

### 6.2 CLI, policy, wasm and schemas

| Area | Existing test coverage | Other evidence | Independent verification |
| --- | --- | --- | --- |
| CLI exit codes / IO errors / subcommands | `crates/guard/tests/cli.rs` 18 black-box tests (`version_flag_prints_guard_3_0_0`, `scan_vulnerable_exits_one_and_names_expected_rules`, `invalid_format_exits_two_with_error_on_stderr`, `scan_missing_candidate_exits_two_with_io_error`, `unknown_subcommand_exits_two`, …) | [v3-project-policy.md](../verification/v3-project-policy.md) §3–§4 | Not independently verified |
| Policy config validation | `policy.rs::config_validation_rejects_bad_inputs`, `wasm_paths_must_be_given_together`, `invalid_today_is_rejected`, `valid_dates_and_today`; 4 published schemas | validator: 8 files / 4 schemas / 0 errors | Not independently verified |
| Policy thresholds / overrides | `policy.rs::fail_on_thresholds_low_medium_high`, `rule_off_moves_findings_to_ignored`, `rule_severity_overrides_raise_and_lower` | policy digests in §4 | Not independently verified |
| Waivers | `policy.rs::active_waiver_suppresses_and_records_reason`, `waiver_function_and_line_matching`, `expired_waiver_does_not_suppress_and_is_listed`, `unused_waiver_is_reported` | dashboard waiver bundle; waivers are CI-local, never on-chain | Not independently verified |
| Wasm gate in policy | `policy.rs::wasm_gate_thresholds`, `wasm_gate_fails_when_changes_meet_threshold`, `prebuilt_pair` | strict/remediated+wasm, wasm-downgrade digests | Not independently verified |
| Digest / report determinism | `policy.rs::digest_is_deterministic_independent_of_today_and_changes_with_outcome`, `schema_field_is_accepted_and_excluded_from_digest`, `report.rs::digest_is_stable_regardless_of_finding_order`, `digest_contains_no_paths_or_timestamps` | repeated runs identical bytes | Not independently verified |
| Markdown / SARIF output | `policy.rs::markdown_summary_*` (3 tests); `sarif.rs::renders_valid_sarif_structure_with_all_rules`, `severity_maps_to_sarif_level`, `results_are_sorted_and_deterministic_without_machine_data`, `policy_sarif_*` (6 tests); `build-site.py` structural assertions | CLI `policy_init_creates_starter_and_refuses_overwrite`; `policy_sarif_format_contains_driver_and_rules` | Not independently verified |
| `attest` / `verify` | `cli.rs::attest_offline_writes_receipt_with_expected_fields`, `verify_demo_receipt_succeeds`, `verify_tampered_receipt_exits_one_with_mismatch` | [v3-project-policy.md](../verification/v3-project-policy.md) §6; testnet evidence | Not independently verified |
| Wasm inspect/diff | `wasm.rs::inspect_decodes_shipped_guarded_wasm`, `inspect_decodes_shipped_registry_timelock_wasm`, `shipped_guarded_and_candidate_differ_only_in_docs_not_interface`, `registry_v1_to_v2_adds_entrypoints_and_type_compatibly_but_not_in_reverse`, `removed_and_changed_entrypoints_fail`, `constructor_changes_are_not_interface_breakages`, `enum_append_is_compatible_but_reorder_and_removal_fail`, `struct_and_event_changes_fail_while_additions_pass`, `malformed_and_stripped_wasms_are_controlled_errors`, `candidate_splitting_is_documented_as_heuristic`; `cli.rs::wasm_diff_reports_pass_and_breaking_change` | [FEATURE-GUIDE.md](../FEATURE-GUIDE.md) §8; limitation: no storage layout recovery | Not independently verified |
| Composite action | v3 Demo jobs in CI (8/8) | [v3-project-policy.md](../verification/v3-project-policy.md) §8, §10 | Not independently verified; Linux-only download path |

### 6.3 Contract entrypoints

| Contract | Entrypoint | Existing tests (`contracts/*/src/test.rs`) | Live testnet evidence | Independent verification |
| --- | --- | --- | --- | --- |
| `guarded` | `__constructor` | `constructor_stores_policy_and_version_is_one` | deploy tx `c86bf8c3…466a`; reads `delay_ledgers() = 1`, later `60` on E3 deployment | Not independently verified |
| `guarded` | `upgrade` | `upgrade_without_any_attestation_is_refused` (the v2 registry pass path is covered by `registry-timelock` tests) | blocked unattested upgrade (simulation `UnreachableCodeReached`, no tx); allowed upgrade `cf4de250…5978`; E4 upgrade `9be3383b…f50d`; E3 delay proof | Not independently verified |
| `guarded` | `version`, `admin`, `registry`, `delay_ledgers` | `constructor_stores_policy_and_version_is_one` | live reads in [testnet.md](../evidence/testnet.md) (`version -> 2`) | Not independently verified |
| `registry` v1 | `__constructor` | `setup()` in all 3 tests; constructor invariants asserted indirectly | deploy tx `978232c4…b112a` | Not independently verified |
| `registry` v1 | `attest` | `quorum_needs_two_distinct_attesters_and_reports_quorum_ledger`, `admin_cannot_attest_its_own_upgrade`, `non_allowlisted_key_cannot_attest` | attestation txs 1–3 (`4bf9df74…`, `2c9b6d2e…`, `1a0133b1…`); self/non-allowlisted rejected in simulation | Not independently verified |
| `registry` v1 | `passing_count`, `upgrade_allowed` | `quorum_needs_two_distinct_attesters_and_reports_quorum_ledger` | `passing_count -> 3`; quorum ledger 6284288 | Not independently verified |
| `registry` v1 | `receipt_count` | exercised by the timelock test suite (same gate shape); no dedicated v1 unit assertion recorded | `receipt_count = 3` recorded on the v2 registry after rotation | Not independently verified |
| `registry-timelock` v2 | `__constructor` | `constructor_rejects_duplicate_attesters`, `constructor_rejects_admin_as_attester`, `constructor_rejects_zero_rotation_delay` | deploy tx `52f9f4e6…ba45`, `rotation_delay() -> 30` | Not independently verified |
| `registry-timelock` v2 | `attest` | `gate_behaves_like_v1_before_rotation`, `admin_cannot_attest_its_own_upgrade`, `non_allowlisted_key_cannot_attest`, `removed_attester_cannot_attest_after_rotation`, `new_attester_can_attest_after_rotation`, `failed_attestations_consume_slots_and_a_full_list_blocks_the_next_attester`, `receipts_grow_unboundedly_with_distinct_pairs` | E4 attestations `6bd23f13…`, `45f3c973…`, `bf90ef85…`; "attestation list full" after rotation | Not independently verified |
| `registry-timelock` v2 | `passing_count`, `upgrade_allowed`, `receipt_count` | `gate_behaves_like_v1_before_rotation`, `rotation_after_delay_rotates_allowlist_and_drops_removed_receipts`, `failed_attestations_consume_slots_…`, `receipts_grow_unboundedly_…` | E4: passing_count 3 -> 2, receipt_count stays 3, `upgrade_allowed(...,3) = false`, `upgrade_allowed(...,2) = true` | Not independently verified |
| `registry-timelock` v2 | `attesters`, `rotation_delay`, `pending_rotation` | asserted across rotation tests (`rotation_after_delay_…`, `re_proposal_resets_approvals`) | E4 live reads | Not independently verified |
| `registry-timelock` v2 | `propose_rotation` | `non_allowlisted_key_cannot_propose`, `admin_cannot_propose_rotation`, `propose_rejects_duplicate_new_addresses`, `propose_rejects_admin_as_new_attester`, `re_proposal_resets_approvals` | E4 propose tx `0c107736…13aa8` | Not independently verified |
| `registry-timelock` v2 | `approve_rotation` | `non_allowlisted_key_cannot_approve`, `duplicate_approval_by_same_attester_is_rejected`, `approve_without_pending_rotation_is_rejected`, `apply_with_single_approval_is_rejected` | E4 approve tx `d0d2448a…098` | Not independently verified |
| `registry-timelock` v2 | `apply_rotation` | `non_allowlisted_key_cannot_apply`, `apply_before_delay_is_rejected`, `rotation_after_delay_rotates_allowlist_and_drops_removed_receipts`, `lying_admin_id_can_only_fail_apply_never_seat_the_admin` | E4 apply-before-delay refused; apply tx `0dcad01f…027` accepted at ledger 6340578 | Not independently verified |
| `candidate` v2 | artifact | `shipped_guarded_and_candidate_differ_only_in_docs_not_interface` (wasm tests) | upload tx `404dfa34…e083`; wasm hash `69da5c21…ac51` | Not independently verified |

G12 storage evidence: `receipts_grow_unboundedly_with_distinct_pairs` and
`failed_attestations_consume_slots_and_a_full_list_blocks_the_next_attester` in
`contracts/registry-timelock/src/test.rs`, plus
[registry-storage-growth.md](../research/registry-storage-growth.md). **Not
independently verified; rent and entry-size limits not measured.**

## 7. What is not claimed

- This is **not an audit report** and contains **no audit findings, rating or
  endorsement**. No third party has reviewed the code.
- No auditor, quote, budget, grant, award, date or booking is asserted;
  all amounts and dates are blank placeholders for the owner.
- Passing tests and corpus labels are the project's own work; they can share
  blind spots with the code.
- No mainnet readiness, no regulatory or legal advice, no guarantee of
  security, no claim that the listed unfixed items are the only issues.

## 8. Owner action list

1. [OWNER] Pin the commit (and tag if different) to be audited; run
   `cargo test --workspace`, fmt, clippy, schema validation and doc-link check
   on that commit and attach the outputs.
2. [OWNER] Decide scope (contracts only / CLI only / full) and fill section 5.1
   placeholders (contact, private disclosure channel).
3. [OWNER] Request real quotes from at least two qualified security providers;
   record only real numbers. Check current SCF or ecosystem grant rules and
   submit the section 5.4 draft only after replacing every placeholder.
4. [OWNER] Ask the auditor whether the report may be published; publish the
   report and the fixes with links, or state honestly that no audit was
   completed.
5. [OWNER] Track each finding as a roadmap item with a verification command;
   do not mark G12 `DONE` until a real audit report and (where applicable)
   fixes exist.
6. [OWNER] G5 code and tests now exist (`registry-hardened`, `guarded-v2`,
   testnet-deployed 2026-12-31); pin the audited commit and include those
   crates in scope. Keep the scanner `syn` AST pass as PLANNED until shipped;
   an audit of planned code is not possible.

## 9. Related documents

- [Threat model and proposed attester runbook](../threat-model.md)
- [Registry hardening design](../design/v5-registry-hardening.md) · [v3 testnet deployment evidence](../evidence/testnet-v3.md)
- [Registry storage growth and rent characterisation](../research/registry-storage-growth.md)
- [Wasm storage-layout limits](../research/wasm-storage-layout.md)
- [Scanner AST design and shipped subset](../design/v4-ast-analysis.md)
- [Rotating attesters design](../design/attester-rotation-timelock.md)
- [Field report v5 (current corpus)](../field-reports/real-scans-v5.md)
- [Field report v4](../field-reports/real-scans-v4.md) · [v3 (frozen release-era)](../field-reports/real-scans-v3.md)
- [v3 project/policy verification](../verification/v3-project-policy.md) · [v2 verification](../verification/v2-policy-gate.md)
- [Testnet evidence](../evidence/testnet.md) · [v3 testnet evidence](../evidence/testnet-v3.md) · [E3 delay proof](../verification/e3-testnet-delay-proof.md) · [E4 rotation proof](../verification/e4-attester-rotation-proof.md)
- [Corpus zero-finding audit](../verification/corpus-zero-finding-audit.md)
- [DoraHacks submission and addenda](../submission.md) · [confirmed submission record](../verification/dorahacks-submission.md)
- [Positioning and funding options](../positioning.md)
- [Pilot onboarding kit](../traction/pilot-onboarding.md)
- [Feature guide](../FEATURE-GUIDE.md) · [CLI tour](../tour/onboarding.md)
- [Roadmap](../../ROADMAP.md) · [Repository README](../../README.md)

# Field Report - `guard 3.0.0` Real-World Corpus Scans, v5 Rerun (Proofgate G13 next wave)

Scan run: **2026-12-29** (rerun after the G13 next-wave scanner changes). Report compiled: **2026-12-29**.

- **Scanner:** `target\release\guard.exe`, `guard 3.0.0` (the same shipped version string, built from `main` at code commit `55635d6`), SHA-256 `5e9527b55aa5f4e03be1ea1c2f8f6f659b01853167a198f5e48bc12ea0582c9f`.
- **Harness:** [`scripts/corpus-scan-v3.py`](../../scripts/corpus-scan-v3.py) (unchanged from the v3/v4 runs; SHA-256 `c04d60f7b4de3c99ffa1ee57f8cd2282395965e1829d58cb06bfe343acf41369`). Because the harness is unchanged, its built-in expected guard SHA still refers to the v3 build and it prints a one-line warning before scanning; it does not alter the scan or the evidence JSON.
- **Environment:** Windows 11 Pro (10.0.22621), Windows PowerShell; Python 3.11.9; `git 2.54.0.windows.1`; network access to github.com. No Rust toolchain was used for the scans (the release binary was executed as-is).
- **Temporary work directory:** `%TEMP%\opencode\corpus-v3` (the harness default work dir; raw per-pair JSON reports, stderr, exit codes and control scans from the final v5 run). The full scan log is `%TEMP%\opencode\corpus-v4\run-v5b.log`.
- **Frozen evidence:** [`docs/field-reports/real-scans-v3.md`](real-scans-v3.md), [`real-scans-v3-results.json`](real-scans-v3-results.json), [`real-scans-v4.md`](real-scans-v4.md) and [`real-scans-v4-results.json`](real-scans-v4-results.json) were **not edited**. This is a separate report for a separate scanner build.
- **Committed evidence JSON:** [`docs/field-reports/real-scans-v5-results.json`](real-scans-v5-results.json), SHA-256 `acbd5d512bf59dde0215e19d18e8f1d5a600e7c25587b3e292cea94e454365a3` (a verbatim copy of the harness output; schema `proofgate-corpus-v3/1`).

The scan and report-generation run itself created no commits, pushes or GitHub issues; repository commits are recorded in [`ROADMAP.md`](../../ROADMAP.md).

## 1. Why there is a v5 rerun, and what changed in the scanner

The v4 report measured 95 findings on the same 20 real-world Soroban pairs and classified **21 TP / 74 FP** (77.9% false positives). Its section 7 and section 8 attributed the remaining FPs and false negatives to three causes: 59 same-name pairing artifacts inside changed files, 15 real helper changes misattributed to entrypoint rules, and 2 Reflector false negatives caused by tree-wide move suppression. The G13 next-wave commit (`55635d6`) addresses them in `crates/guard/src/scan.rs`:

1. **Impl-block-aware pairing (phase C):** `FnInfo` now records `impl_target: Option<String>` (normalised key: inherent `Type`, trait impl `Trait:Type`), `in_contractimpl: bool` and `is_trait_impl: bool`. `extract_impls()` records impl byte ranges; `pair_candidate()` prefers the same `impl_target` + name and only falls back to a name-only match when no impl-qualified counterpart exists. This removes the 59 OpenZeppelin same-name pairing FPs (a contract-trait method and a storage helper with the same name no longer pair with each other).
2. **Crate-scoped move resolution (phase D):** `SourceFile` stores `crate_root` (nearest ancestor directory containing `Cargo.toml`). `candidate_has_signature()` searches only the candidate crate that owns the baseline file when that crate still exists (`crate_dirs()` walks the candidate tree for `Cargo.toml` directories using the same exclusion rules as `read_sources()`); if the crate manifest disappeared (a crate rename such as `pulse_token` -> `stellar_trade_token`), it falls back to the whole candidate tree. This restores the 2 Reflector Beam removals that v4 missed, keeps the tradehub crate rename resolved through the whole-tree rename fallback, and prevents a same-signature function in another crate from excusing a removal in a crate that still exists.
3. **`#[contractimpl]` entrypoint gating (phase E, helper-vs-entrypoint half):** `is_entry_point()` decides entrypoint identity. When any scanned function in the baseline or candidate is inside a `#[contractimpl]` block (`gate_on_contractimpl`), only methods of `#[contractimpl]` blocks count: inherent `pub fn` methods or trait-impl methods (which carry no `pub` keyword). `__constructor` is excluded. Free `pub fn` helpers outside `#[contractimpl]` are ignored by the entrypoint rules. Trees with no `#[contractimpl]` anywhere keep the legacy `pub fn` rule so synthetic unit tests and fixture digests stay byte-identical.

Verification for the scanner change: `cargo test --workspace` passes **169 executed / 135 unique** tests (guard 141 executed / 107 unique: 78 unit, 18 CLI, 45 `parser_props` = 11 property tests + 34 re-run scan/report module tests via the `#[path]` include); `cargo fmt --all -- --check` exit 0; `cargo clippy --workspace --all-targets -- -D warnings` clean; the vulnerable-fixture report digest is unchanged (`a4c68303470141ed73ca029cacc1299a346d7ca04f58b136c13e5a20a42c5127`).

The same 20 pinned baseline -> candidate pairs and the same harness are used as in v3/v4. The scan was run with `--jobs 1 --self-scan` so the shared blobless clone cache could not race; all 20 pairs produced records.

## 2. What was scanned, how, and how findings were classified

**Corpus.** 20 distinct public Soroban/Stellar Rust repositories (20 pinned baseline -> candidate pairs), the same pinned refs and full commit SHAs as v3/v4 (listed in section 4). No upstream repository was built or tested; this is source-text static scanning plus manual reading of both pinned trees and `git diff` for each finding.

**Control scans.** With `--self-scan`, each pair's base tree was also scanned against itself. For the 19 pairs that produced a JSON report the control scan produced **0 findings** (v4: 0; v3: 156). The one remaining failed pair (QuickLendX) also fails the control scan with the same exit 2. Raw control records are in the harness `summary.json` / the committed evidence copy (20 records, `self_scan_findings_count: 0` for every valid pair, QuickLendX control exit 2).

**Classification rubric (identical to v3/v4, per-finding rule-claim evaluation).**

- **TRUE POSITIVE (TP):** the finding points at a real breaking change in the pinned diff that matches the rule's claim: a public contract entrypoint (`#[contractimpl]` method, including trait-impl methods without `pub`, or exported contract-trait entrypoint) was removed or changed signature/type, or a public storage-key / enum interface genuinely drifted. **26 findings** are TP.
- **FALSE POSITIVE (FP):** anything else: unchanged or mispaired code; moved, re-exported or renamed code reported as removed; a candidate-wide heuristic firing on unchanged gated helper code; or a non-entrypoint helper/function reported as a public contract entrypoint (even when that helper really changed). **0 findings** are FP.
- **UNCLEAR:** cannot be decided from the pinned trees. **0**; every finding was traced by reading the pinned source.

**Judgement calls:** none are needed in v5. Every finding is located on the real contract entrypoint or the real storage/enum definition it claims. The two alternative rubrics disclosed in v4 (strict-location, loose helper-any-change) both collapse to the same **26 TP / 0 FP** result here because there are no helper-located findings left. The Blend drop-list findings now sit on the actual trait-impl entrypoints (`Backstop::initialize`, `Emitter::drop`), and the past helper-misattribution findings are gone rather than re-labelled.

## 3. Aggregate results (v5 vs v4 vs v3)

| Metric | v3 (2026-12-25/27) | v4 (2026-12-29) | v5 (2026-12-29) | Change v4 -> v5 |
| --- | ---: | ---: | ---: | ---: |
| Repository pairs pinned and scanned | 20 | 20 | 20 | 0 |
| Pairs that produced a valid JSON report | 18 | 19 | 19 | 0 |
| Pairs that failed with exit code 2 (parse error, no report / no verdict) | 2 | 1 | 1 | 0 |
| Pairs with at least one finding | 12 | 9 | 8 | -1 |
| Zero-finding pairs (exit 0 / pass) | 6 | 10 | 11 | +1 |
| **Total findings** | **242** (19 high, 223 medium, 0 low) | **95** (17 high, 78 medium, 0 low) | **26** (6 high, 20 medium, 0 low) | **-69 (-72.6%)** |
| **TRUE POSITIVE** | **21** (6 high, 15 medium, 0 low) = 8.7% | **21** (6 high, 15 medium, 0 low) = 22.1% | **26** (6 high, 20 medium, 0 low) = **100%** | +5 TP, +77.9 pp precision |
| **FALSE POSITIVE** | **221** (13 high, 208 medium, 0 low) = 91.3% | **74** (11 high, 63 medium, 0 low) = 77.9% | **0** (0 high, 0 medium, 0 low) = 0% | **-74 (-100%)** |
| **UNCLEAR** | **0** | **0** | **0** | 0 |
| Pairs with at least one TP | 6 | 7 | 8 | +1 (soroban-example-dapp) |
| Pairs whose findings are all FP | 6 of 12 | 2 of 9 | 0 of 8 | -2 |
| Findings reproduced on base-vs-base control scans | 156 (all FP) | 0 | 0 | 0 |

**True positives by kind (26):**

- **18 entrypoint-rule TPs (all correctly located):**
  - 11 `entrypoint-removed`: 5 Reflector Beam `#[contractimpl]` methods (`estimate_retention_cost`, `extend_asset_ttl`, `invocation_costs`, `estimate_cost`, `set_invocation_costs_config`), 3 soroban-example-dapp trait-impl methods (`authorized`, `clawback`, `set_authorized`), 1 D-Indexer `get_recovery`, 1 soroswap trait-impl `get_reserves`, 1 soroban-examples `share_id`.
  - 4 `entrypoint-signature-changed`: 2 OpenZeppelin multisig factory entrypoints (`predict_address`, `deploy`), 1 Kolo `payout`, 1 D-Indexer `initiate_recovery`.
  - 3 `entrypoint-type-changed`: 2 Blend trait-impl methods (`initialize`, `drop`, `Map` -> `Vec` drop-list parameter), 1 soroban-examples `transfer` (`Address` -> `MuxedAddress`).
- **6 soroban-examples `DataKey` storage findings (all high):** 1 `storage-key-drift` (variant set changed: `TokenShare` removed, `Shares(Address)` added) + 5 `storage-key-type-changed` (encoding changed from manual `u32` discriminants to `#[contracttype]` symbol-keyed unit variants).
- **2 OpenZeppelin enum findings:** `SpendingLimitError` public error-code change (medium, low practical impact) and `VotesStorageKey` checkpoint-key rename (medium severity as reported, high practical storage impact).

**False positives by cause (0):**

| Cause | v3 count | v4 count | v5 count |
| --- | ---: | ---: | ---: |
| Same-name function pairing inside a changed file (phantom visibility/auth findings) | 154 | 59 | 0 |
| Candidate-only `upgrade-unprotected` whole-tree heuristic on unchanged gated helper code | 2 | 0 | 0 |
| Moved/re-exported or renamed code reported as `entrypoint-removed` | 50 | 0 | 0 |
| Real change to a non-entrypoint helper, rule misattributed | 15 | 15 | 0 |
| **Total FP** | **221** | **74** | **0** |

**Verdict reliability.**

- `guard` exited 1 / `fail` on 1 pair: soroban-examples (8 TP / 0 FP, 6 high + 2 medium). All 8 findings are real changes, so the fail verdict is now driven only by true positives.
- `guard` exited 0 / `pass` on 18 completed pairs. Seven of those passes carry only TP findings, all medium severity: D-Indexer (2), OpenZeppelin (4), Reflector (5), Kolo (1), Blend (2), soroswap (1) and soroban-example-dapp (3). Scan-level verdicts fail only on high-severity findings, and the default `policy.fail_on` is `high` (`guard policy init` writes `fail_on: "medium"`). The scanner classification is correct; a medium-severity ABI break does not by itself trip the default high threshold.
- Eleven completed pairs produced zero findings.
- Of the 6 high-severity findings in v5, **all 6 are TP** (the six `DataKey` findings in stellar/soroban-examples); there are no high-severity FPs.
- Zero findings is not proof of safety: the eleven zero-finding pairs were audited on 2026-01-01 ? 9 true negatives, 2 false negatives (`docs/verification/corpus-zero-finding-audit.md`).

## 4. Pinned pairs and scan outcomes

Dates are commit author dates (`%ad --date=short`). `Changed .rs` is the number of changed `.rs` paths recorded by the harness (`git -c diff.renames=false diff --name-only`). `Control` is the number of findings from scanning the base tree against itself. Findings counts show `high/medium/low`.

| # | Repository | Base ref -> candidate ref | Base date | Candidate date | Changed .rs | Control | v3 findings | v4 findings | v5 findings (h/m/l) | Exit / verdict |
| ---: | --- | --- | --- | --- | ---: | ---: | ---: | ---: | --- | --- |
| 1 | OpenZeppelin/stellar-contracts | `v0.8.0` -> `v0.9.0-rc.1` | 2026-10-20 | 2026-12-04 | 108 | 0 | 167 | 69 | 4 (0/4/0) | 0 / pass |
| 2 | blend-capital/blend-contracts-v2 | `c19abee^` -> `c19abee` | 2025-04-10 | 2025-04-14 | 10 | 0 | 6 | 0 | 0 (0/0/0) | 0 / pass |
| 3 | blend-capital/blend-contracts | `1c1daba^1` -> `1c1daba` | 2024-04-30 | 2024-05-01 | 17 | 0 | 9 | 3 | 2 (0/2/0) | 0 / pass |
| 4 | soroswap/core | `fdc28f6^` -> `fdc28f6` | 2024-12-17 | 2024-12-18 | 4 | 0 | 4 | 1 | 1 (0/1/0) | 0 / pass |
| 5 | stellar/soroban-examples | `v22.0.1` -> `v23.0.0` | 2024-12-06 | 2025-09-04 | 37 | 0 | 8 | 8 | 8 (6/2/0) | 1 / fail |
| 6 | stellar/soroban-example-dapp | `ceb40b8^` -> `ceb40b8` | 2023-09-19 | 2023-09-19 | 9 | 0 | 2 | 2 | 3 (0/3/0) | 0 / pass |
| 7 | Trustless-Work/trustlesswork-smart-contract-stellar | `22a0b23^` -> `22a0b23` | 2026-06-18 | 2026-09-15 | 2 | 0 | 0 | 0 | 0 (0/0/0) | 0 / pass |
| 8 | script3/soroban-governor | `v1.1.0` -> `v1.1.1` | 2024-06-18 | 2024-07-09 | 1 | 0 | 1 | 0 | 0 (0/0/0) | 0 / pass |
| 9 | axelarnetwork/axelar-amplifier-stellar | `213994e^` -> `213994e` | 2026-09-08 | 2026-09-08 | 5 | 0 | 0 | 0 | 0 (0/0/0) | 0 / pass |
| 10 | Stellar-Sentinel/sentinel-contracts | `60d5116^1` -> `60d5116` | 2026-11-23 | 2026-11-23 | 2 | 0 | 0 | 0 | 0 (0/0/0) | 0 / pass |
| 11 | Stellar-Kolo/kolo-contracts | `87acbc3^` -> `87acbc3` | 2026-11-04 | 2026-11-05 | 2 | 0 | 1 | 1 | 1 (0/1/0) | 0 / pass |
| 12 | Stellar-tradehub/stellar-trade-contracts | `fec1a7e^` -> `fec1a7e` | 2026-09-01 | 2026-10-07 | 10 | 0 | 24 | 0 | 0 (0/0/0) | 0 / pass |
| 13 | Meet-hybrid/soroban-forge | `8014435^` -> `8014435` | 2026-12-24 | 2026-12-24 | 2 | 0 | 8 | 0 | 0 (0/0/0) | 0 / pass |
| 14 | Pactwright/Pactwright-contracts | `d8cd197^1` -> `d8cd197` | 2026-12-04 | 2026-12-05 | 8 | 0 | 2 | 2 | 0 (0/0/0) | 0 / pass |
| 15 | yieldstream-org/yieldstream-contract | `22e8533^` -> `22e8533` | 2026-11-06 | 2026-12-02 | 12 | 0 | 0 | 0 | 0 (0/0/0) | 0 / pass |
| 16 | Kinlock-Org/kinlock-contracts | `bindings-v0.1.0` -> `bindings-v0.2.0` | 2026-10-07 | 2026-11-01 | 7 | 0 | 0 | 0 | 0 (0/0/0) | 0 / pass |
| 17 | D-Indexer/Indexer-Contract | `d6fee20^1` -> `d6fee20` | 2026-12-21 | 2026-12-21 | 9 | 0 | n/a (exit 2) | 2 | 2 (0/2/0) | 0 / pass |
| 18 | Stellar-Policy-Pay/contracts | `1c28689^` -> `1c28689` | 2026-12-04 | 2026-12-14 | 6 | 0 | 0 | 0 | 0 (0/0/0) | 0 / pass |
| 19 | Reflector-Network/reflector-contract | `v6.0.1` -> `v7.1.0` | 2026-07-23 | 2026-10-12 | 14 | 0 | 10 | 7 | 5 (0/5/0) | 0 / pass |
| 20 | QuickLendX/quicklendx-protocol | `7f89336^` -> `7f89336` | 2026-12-24 | 2026-12-24 | 6 | n/a | n/a (exit 2) | n/a | n/a | failed (exit 2) |

Full 40-character commit SHAs (identical to v3/v4; pinned in the harness):

| Repository | Base SHA | Candidate SHA |
| --- | --- | --- |
| OpenZeppelin/stellar-contracts | `ddc327eb92d63709436da3a8455f641c2d5476c5` | `1f88887cacd8b4788226db406dbee32527293858` |
| blend-capital/blend-contracts-v2 | `b1ad8e75071d1ccc92953b1e5c0bcaf6fc2bd828` | `c19abee5b9be4f49e0cda9057e87d343e5dcc095` |
| blend-capital/blend-contracts | `454b47d96e0cfbeefe992b9e4c5e9a69d6def11e` | `1c1dabab2a6a71f6354d6d59f4307b99760ef3eb` |
| soroswap/core | `25e757428db43e04408c325add39582077bf8c85` | `fdc28f6b0d422263ba509b2ebbc573ac1b897aec` |
| stellar/soroban-examples | `7da05b2dd50e88f25eb7f865c279709c0cbf9cd8` | `b46f4e0c9dccc9e51980b559915f52d8b94e9236` |
| stellar/soroban-example-dapp | `254a8dffc87d4aaf2630ac9f0172a2ea6ae4aea0` | `ceb40b88b8b5c59b288e78996afcfd08fe22f56c` |
| Trustless-Work/trustlesswork-smart-contract-stellar | `28ab698967578c862939235d8a135432d9e103df` | `22a0b23f71f7e716ca8e1cc20aaf645566641aab` |
| script3/soroban-governor | `3bc8edada92c9e09083a8df919d0727d88944e40` | `a2ac6de81055be5bd13e31f922c9546309bfdb8a` |
| axelarnetwork/axelar-amplifier-stellar | `de56e8624271ea3c8c6b7b6f7da2cc79a2e33100` | `213994e083f2c8148fba0f57d9dae6a971caaab4` |
| Stellar-Sentinel/sentinel-contracts | `60eae202e700589e902088054cf0d0ea7b20043a` | `60d51161b34c69165031a0d418c7de69c3d7e9f1` |
| Stellar-Kolo/kolo-contracts | `89e549542224c6dff165628f04e6a93d5ec09aaa` | `87acbc384795267ec4a3dac1e9d3754c2d42d4fb` |
| Stellar-tradehub/stellar-trade-contracts | `2dcdff25c7d06fc1a3d9dcefd1d1dd93f8e8293d` | `fec1a7e87ecb100c27aaea602f719f21747a2a03` |
| Meet-hybrid/soroban-forge | `ebd7d89b66c0742455ec6a571fb2182f624c2861` | `80144350bc144d12fb01c3534e4b7466ce065d5a` |
| Pactwright/Pactwright-contracts | `523caccf15cf168883f4f5442df8dcc15b3354a4` | `d8cd197260b519725a3a6d33ccbd78faac3cf03a` |
| yieldstream-org/yieldstream-contract | `e3fbd27a81388226a6f7cfb75f1dfad37c633087` | `22e8533dee1cc3bb935da8b205dfecb6a4114d2e` |
| Kinlock-Org/kinlock-contracts | `a488b7a224e94cd6c430b55ac248fa3505889680` | `7b8125e75999849928572a28067a607b3da04dfd` |
| D-Indexer/Indexer-Contract | `4e545d2eea58ae0a935136afe8ad30fd1e48d241` | `d6fee200c44aabfa377e1f7208e572ba8a085234` |
| Stellar-Policy-Pay/contracts | `2178e739e4bc193d5668bc2ed5b347f5039ef08d` | `1c286898eac7cf07cb08f5275d166aafa7a2145b` |
| Reflector-Network/reflector-contract | `42f3116b0c5ea335181508c926e5ec48d67af419` | `6fece3b6efab3c855e920c450e3a2822f14df405` |
| QuickLendX/quicklendx-protocol | `87848be2146bda20fb6b40cf221eababaa81dc8b` | `7f89336a06736f89c5df4644a94fbc3b5cd3c9c9` |

## 5. Findings and classification by repository

Each repository below shows the pair metadata, a short account of what the diff is, then its findings. `Location` is candidate-tree file and line as printed by `guard`; `Class` is the manual classification. Every occurrence is counted. Subtotals sum to the aggregate in section 3. Zero-finding pairs are listed at the end of this section; the one failed pair is in section 6.

### OpenZeppelin/stellar-contracts - 4 findings (4 TP / 0 FP)

Pair: `v0.8.0` -> `v0.9.0-rc.1`; base `ddc327eb92d63709436da3a8455f641c2d5476c5` (2026-10-20) -> candidate `1f88887cacd8b4788226db406dbee32527293858` (2026-12-04); candidate subject: Smart Accounts: add recipient guard policy (#1008). Changed `.rs` files: 108; exit 0 (pass).

**4 TP / 0 FP**. The 4 TPs are unchanged from v3/v4: 2 new `name: String` arguments on the multisig factory example's `#[contractimpl]` entrypoints `predict_address` and `deploy`, plus 2 enum-drift findings (`SpendingLimitError` public error codes and `VotesStorageKey` checkpoint storage keys). All 65 v4 FPs are gone: **59 same-name duplicate-pairing artifacts** in five changed token-extension `storage.rs` files are eliminated by impl-block-aware pairing (the trait method now pairs with the trait method, the storage helper with the helper), and **6 governor storage helper changes** (`propose`, `execute`, `queue`, `cast_vote`, `get_proposal_state`, `check_proposal_state`) are eliminated by `#[contractimpl]` gating (they are free library helpers, not contract entrypoints).

| # | Rule | Severity | Location | Function | Class | Reason |
| ---: | --- | --- | --- | --- | --- | --- |
| 1 | `entrypoint-signature-changed` | medium | `examples/multisig-smart-account/factory/src/contract.rs:43` | `predict_address` | **TP** | Real `#[contractimpl]` entrypoint signature change in the multisig factory example: gained the new `name: String` parameter (4 -> 5 parameters); every caller of the contract ABI breaks. |
| 2 | `entrypoint-signature-changed` | medium | `examples/multisig-smart-account/factory/src/contract.rs:59` | `deploy` | **TP** | Real `#[contractimpl]` entrypoint signature change in the multisig factory example: gained the new `name: String` parameter (4 -> 5 parameters); every caller of the contract ABI breaks. |
| 3 | `enum-variant-drift` | medium | `packages/accounts/src/policies/spending_limit.rs:166` | `-` | **TP** | Real public error-code drift: the `SpendingLimitError` variants changed in the release (`HistoryCapacityExceeded` removed, `MathOverflow` appended), so error codes returned by the contract changed (medium, low practical impact). |
| 4 | `enum-variant-drift` | medium | `packages/governance/src/votes/storage.rs:58` | `-` | **TP** | Real storage-key drift: `#[contracttype] VotesStorageKey` checkpoint variants were renamed (`DelegateCheckpoint` -> `DelegateCheckpointChunk`, `TotalSupplyCheckpoint` -> `TotalSupplyCheckpointChunk`); keys stored under the old variant names no longer decode. |

### blend-capital/blend-contracts - 2 findings (2 TP / 0 FP)

Pair: `1c1daba^1` -> `1c1daba`; base `454b47d96e0cfbeefe992b9e4c5e9a69d6def11e` (2024-04-30) -> candidate `1c1dabab2a6a71f6354d6d59f4307b99760ef3eb` (2024-05-01); candidate subject: Merge pull request #225 from blend-capital/map-env-bug. Changed `.rs` files: 17; exit 0 (pass).

Merge commit PR #225 (`1c1daba`, map-env-bug) vs first parent. **2 TP / 0 FP** (2 medium; verdict pass). The v4 helper-located findings (`backstop/src/storage.rs::get_drop_list`, `::set_drop_list`, `emitter/src/emitter.rs::execute_drop`) are gone, and the scanner now reports the actual `#[contractimpl]` trait-impl entrypoints, whose methods have no `pub` keyword: `impl Backstop for BackstopContract { fn initialize(...) }` and `impl Emitter for EmitterContract { fn drop(...) }`. Both really changed the drop-list parameter type `Map<Address,i128>` -> `Vec<(Address,i128)>`.

| # | Rule | Severity | Location | Function | Class | Reason |
| ---: | --- | --- | --- | --- | --- | --- |
| 1 | `entrypoint-type-changed` | medium | `backstop/src/contract.rs:180` | `initialize` | **TP** | Real PR #225 breaking type change on the `#[contractimpl]` trait-impl entrypoint `Backstop::initialize`: drop-list parameter `Map<Address,i128>` -> `Vec<(Address,i128)>`; public ABI break. |
| 2 | `entrypoint-type-changed` | medium | `emitter/src/contract.rs:138` | `drop` | **TP** | Real PR #225 breaking type change on the `#[contractimpl]` trait-impl entrypoint `Emitter::drop`: drop-list parameter `Map<Address,i128>` -> `Vec<(Address,i128)>`; public ABI break. |

### soroswap/core - 1 findings (1 TP / 0 FP)

Pair: `fdc28f6^` -> `fdc28f6`; base `25e757428db43e04408c325add39582077bf8c85` (2024-12-17) -> candidate `fdc28f6b0d422263ba509b2ebbc573ac1b897aec` (2024-12-18); candidate subject: add_get_reserves_with_pair. Changed `.rs` files: 4; exit 0 (pass).

**1 TP / 0 FP**. The TP is the same real removal/rename of the contract-trait entrypoint `SoroswapLibraryTrait::get_reserves` (replaced by `get_reserves_with_factory`/`get_reserves_with_pair`), now reported at its real definition in the `#[contractimpl] impl SoroswapLibraryTrait for SoroswapLibrary` block in `contracts/library/src/lib.rs` instead of the free helper in `reserves.rs`.

| # | Rule | Severity | Location | Function | Class | Reason |
| ---: | --- | --- | --- | --- | --- | --- |
| 1 | `entrypoint-removed` | medium | `contracts/library/src/lib.rs:201` | `get_reserves` | **TP** | Real removal/rename of the `#[contractimpl]` trait-impl entrypoint `SoroswapLibraryTrait::get_reserves`; public ABI break. |

### stellar/soroban-examples - 8 findings (8 TP / 0 FP)

Pair: `v22.0.1` -> `v23.0.0`; base `7da05b2dd50e88f25eb7f865c279709c0cbf9cd8` (2024-12-06) -> candidate `b46f4e0c9dccc9e51980b559915f52d8b94e9236` (2025-09-04); candidate subject: Update examples to use SDK v23. (#380). Changed `.rs` files: 37; exit 1 (fail).

Release pair v22.0.1 -> v23.0.0. **8 TP / 0 FP**. The 7 v4 TPs remain: the removal of public `#[contractimpl]` entrypoint `share_id` in `liquidity_pool` plus 6 high `DataKey` storage findings (1 `storage-key-drift` + 5 `storage-key-type-changed`; encoding changed from manual `u32` discriminants to `#[contracttype]` symbol-keyed unit variants). The 1 v4 FP (`create_share_token` in the deleted helper module `liquidity_pool/src/token.rs`) is gone because it was a free helper, not a `#[contractimpl]` entrypoint. One new TP is now visible through trait-impl pairing: `token/src/contract.rs` implements `token::Interface` (from `soroban_sdk`) inside `#[contractimpl]`, and its `transfer` parameter type changed from `Address` to `MuxedAddress`. Verdict fail is driven by the 6 high TPs.

| # | Rule | Severity | Location | Function | Class | Reason |
| ---: | --- | --- | --- | --- | --- | --- |
| 1 | `entrypoint-removed` | medium | `liquidity_pool/src/lib.rs:178` | `share_id` | **TP** | Real removal of public `#[contractimpl]` entrypoint `share_id` in `liquidity_pool`; public ABI break. |
| 2 | `storage-key-drift` | high | `liquidity_pool/src/lib.rs:10` | `-` | **TP** | Real high-severity storage-key drift: `DataKey` changed from manual `u32` discriminants to `#[contracttype]` symbol-keyed unit variants (`TokenShare` removed, `Shares(Address)` added); values stored under the old keys no longer decode. |
| 3 | `storage-key-type-changed` | high | `liquidity_pool/src/lib.rs:10` | `-` | **TP** | Real high-severity storage-key drift: `DataKey::TokenA` encoding changed from explicit `TokenA=0` (`#[repr(u32)]`) to a `#[contracttype]` unit variant. |
| 4 | `storage-key-type-changed` | high | `liquidity_pool/src/lib.rs:10` | `-` | **TP** | Real high-severity storage-key drift: `DataKey::TokenB` encoding changed from explicit `TokenB=1` (`#[repr(u32)]`) to a `#[contracttype]` unit variant. |
| 5 | `storage-key-type-changed` | high | `liquidity_pool/src/lib.rs:10` | `-` | **TP** | Real high-severity storage-key drift: `DataKey::TotalShares` encoding changed from explicit `TotalShares=3` (`#[repr(u32)]`) to a `#[contracttype]` unit variant. |
| 6 | `storage-key-type-changed` | high | `liquidity_pool/src/lib.rs:10` | `-` | **TP** | Real high-severity storage-key drift: `DataKey::ReserveA` encoding changed from explicit `ReserveA=4` (`#[repr(u32)]`) to a `#[contracttype]` unit variant. |
| 7 | `storage-key-type-changed` | high | `liquidity_pool/src/lib.rs:10` | `-` | **TP** | Real high-severity storage-key drift: `DataKey::ReserveB` encoding changed from explicit `ReserveB=5` (`#[repr(u32)]`) to a `#[contracttype]` unit variant. |
| 8 | `entrypoint-type-changed` | medium | `token/src/contract.rs:120` | `transfer` | **TP** | Real `#[contractimpl]` trait-impl entrypoint (`impl token::Interface for Token`) parameter-type change: `to` changed from `Address` to `MuxedAddress`; public ABI break. |

### stellar/soroban-example-dapp - 3 findings (3 TP / 0 FP)

Pair: `ceb40b8^` -> `ceb40b8`; base `254a8dffc87d4aaf2630ac9f0172a2ea6ae4aea0` (2023-09-19) -> candidate `ceb40b88b8b5c59b288e78996afcfd08fe22f56c` (2023-09-19); candidate subject: build: update for preview 11. Changed `.rs` files: 9; exit 0 (pass).

**3 TP / 0 FP** (was 0 TP / 2 FP in v4). In the baseline, `contracts/abundance/src/contract.rs` has `#[contractimpl] impl TokenTrait for Token` with trait-impl methods without `pub`; the candidate replaces that with `#[contractimpl] impl Token` (3 inherent `pub fn`) plus `#[contractimpl] impl token::Interface for Token` (the SDK token interface). Three baseline entrypoints - `authorized`, `clawback` and `set_authorized` - were removed from the exported token interface. The two v4 false positives (`balance.rs` helpers `is_authorized` and `write_authorization`) are gone via `#[contractimpl]` gating.

| # | Rule | Severity | Location | Function | Class | Reason |
| ---: | --- | --- | --- | --- | --- | --- |
| 1 | `entrypoint-removed` | medium | `contracts/abundance/src/contract.rs:105` | `authorized` | **TP** | Real removal of the `#[contractimpl]` trait-impl entrypoint `TokenTrait::authorized`; the candidate's `token::Interface` impl does not provide it. Public ABI break. |
| 2 | `entrypoint-removed` | medium | `contracts/abundance/src/contract.rs:158` | `clawback` | **TP** | Real removal of the `#[contractimpl]` trait-impl entrypoint `TokenTrait::clawback`; the candidate's `token::Interface` impl does not provide it. Public ABI break. |
| 3 | `entrypoint-removed` | medium | `contracts/abundance/src/contract.rs:169` | `set_authorized` | **TP** | Real removal of the `#[contractimpl]` trait-impl entrypoint `TokenTrait::set_authorized`; the candidate's `token::Interface` impl does not provide it. Public ABI break. |

### Stellar-Kolo/kolo-contracts - 1 findings (1 TP / 0 FP)

Pair: `87acbc3^` -> `87acbc3`; base `89e549542224c6dff165628f04e6a93d5ec09aaa` (2026-11-04) -> candidate `87acbc384795267ec4a3dac1e9d3754c2d42d4fb` (2026-11-05); candidate subject: feat: support partial payouts in payout(). Changed `.rs` files: 2; exit 0 (pass).

**1 TP / 0 FP**: public `#[contractimpl]` entrypoint `payout` gained `amount: Option<i128>` (2 -> 3 parameters); medium, so the gate passes.

| # | Rule | Severity | Location | Function | Class | Reason |
| ---: | --- | --- | --- | --- | --- | --- |
| 1 | `entrypoint-signature-changed` | medium | `contracts/src/lib.rs:419` | `payout` | **TP** | Real `#[contractimpl]` entrypoint signature change: `payout` gained `amount: Option<i128>` (2 -> 3 parameters); public ABI break. |

### D-Indexer/Indexer-Contract - 2 findings (2 TP / 0 FP)

Pair: `d6fee20^1` -> `d6fee20`; base `4e545d2eea58ae0a935136afe8ad30fd1e48d241` (2026-12-21) -> candidate `d6fee200c44aabfa377e1f7208e572ba8a085234` (2026-12-21); candidate subject: Merge pull request #436 from thenuemdev-lang/simple/315-316-317-318. Changed `.rs` files: 9; exit 0 (pass).

**2 TP / 0 FP** - unchanged from v4: both are real public `#[contractimpl]` `FolderContract` entrypoint changes in `src/lib.rs`: `initiate_recovery` gained `guardian: Address` (3 -> 4 parameters), and `get_recovery(env, owner)` was removed and replaced by `get_recovery_request(env, request_id)`. Both medium, so the gate passes.

| # | Rule | Severity | Location | Function | Class | Reason |
| ---: | --- | --- | --- | --- | --- | --- |
| 1 | `entrypoint-signature-changed` | medium | `src/lib.rs:650` | `initiate_recovery` | **TP** | Real `#[contractimpl]` entrypoint signature change: `initiate_recovery` gained `guardian: Address` (3 -> 4 parameters) in the recovery rework; public ABI break. |
| 2 | `entrypoint-removed` | medium | `src/lib.rs:578` | `get_recovery` | **TP** | Real removal of public `#[contractimpl]` entrypoint `get_recovery(env, owner)`; replaced by `get_recovery_request(env, request_id)`. Public ABI break. |

### Reflector-Network/reflector-contract - 5 findings (5 TP / 0 FP)

Pair: `v6.0.1` -> `v7.1.0`; base `42f3116b0c5ea335181508c926e5ec48d67af419` (2026-07-23) -> candidate `6fece3b6efab3c855e920c450e3a2822f14df405` (2026-10-12); candidate subject: Beam prepaid access (#34). Changed `.rs` files: 14; exit 0 (pass).

Release pair v6.0.1 -> v7.1.0 (Beam prepaid-access rewrite). **5 TP / 0 FP**, all medium; verdict pass. All 5 are public `#[contractimpl]` methods of `impl BeamOracleContract` in `beam-contract/src/lib.rs` that were removed in v7.1.0: `estimate_retention_cost`, `extend_asset_ttl`, `invocation_costs`, `estimate_cost` and `set_invocation_costs_config` - a deliberate breaking contract-ABI change. The two removals that v4 missed (`estimate_retention_cost`, `extend_asset_ttl`) are restored because crate-scoped move resolution no longer accepts same-signature functions from `oracle/src/price_oracle.rs` or `pulse-contract/src/lib.rs` (other crates in the same repository). The 4 v4 `beam-contract/src/cost.rs` helper FPs are gone via `#[contractimpl]` gating, while the 3 v4 TPs (`invocation_costs`, `estimate_cost`, `set_invocation_costs_config`) remain. (The `PriceOracleContractBase::version` FP belonged to v3 and was already absent from v4; it is not reported in v5 either.)

| # | Rule | Severity | Location | Function | Class | Reason |
| ---: | --- | --- | --- | --- | --- | --- |
| 1 | `entrypoint-removed` | medium | `beam-contract/src/lib.rs:117` | `estimate_retention_cost` | **TP** | Real removal of a public `#[contractimpl]` `BeamOracleContract` entrypoint in the v7.1.0 prepaid-access rewrite; deliberate breaking contract-ABI change. |
| 2 | `entrypoint-removed` | medium | `beam-contract/src/lib.rs:136` | `extend_asset_ttl` | **TP** | Real removal of a public `#[contractimpl]` `BeamOracleContract` entrypoint in the v7.1.0 prepaid-access rewrite; deliberate breaking contract-ABI change. |
| 3 | `entrypoint-removed` | medium | `beam-contract/src/lib.rs:154` | `invocation_costs` | **TP** | Real removal of a public `#[contractimpl]` `BeamOracleContract` entrypoint in the v7.1.0 prepaid-access rewrite; deliberate breaking contract-ABI change. |
| 4 | `entrypoint-removed` | medium | `beam-contract/src/lib.rs:167` | `estimate_cost` | **TP** | Real removal of a public `#[contractimpl]` `BeamOracleContract` entrypoint in the v7.1.0 prepaid-access rewrite; deliberate breaking contract-ABI change. |
| 5 | `entrypoint-removed` | medium | `beam-contract/src/lib.rs:321` | `set_invocation_costs_config` | **TP** | Real removal of a public `#[contractimpl]` `BeamOracleContract` entrypoint in the v7.1.0 prepaid-access rewrite; deliberate breaking contract-ABI change. |

### Zero-finding pairs (11)

These completed pairs produced zero findings in v5 (and zero control findings): `blend-capital/blend-contracts-v2`, `Trustless-Work/trustlesswork-smart-contract-stellar`, `script3/soroban-governor`, `axelarnetwork/axelar-amplifier-stellar`, `Stellar-Sentinel/sentinel-contracts`, `Stellar-tradehub/stellar-trade-contracts`, `Meet-hybrid/soroban-forge`, `yieldstream-org/yieldstream-contract`, `Kinlock-Org/kinlock-contracts`, `Stellar-Policy-Pay/contracts`, `Pactwright/Pactwright-contracts`.

Two pairs that had findings in v4 are now clean: `Pactwright/Pactwright-contracts` (2 helper FPs -> 0 via `#[contractimpl]` gating; the `hashing.rs` functions are free `pub fn` helpers) and `Stellar-tradehub/stellar-trade-contracts` (already 0 in v4; the crate-scoped move check was verified to still resolve the `pulse_token` -> `stellar_trade_token` rename by whole-tree fallback when the baseline crate manifest is gone).

## 6. Failed pair (exit code 2, no verdict, not counted as clean)

### QuickLendX/quicklendx-protocol - exit 2 (parse error)

Pair: `7f89336^` -> `7f89336`; base `87848be2146bda20fb6b40cf221eababaa81dc8b` -> candidate `7f89336a06736f89c5df4644a94fbc3b5cd3c9c9`; 6 changed `.rs` files.

`guard` stderr (verbatim):

```text
guard: error: parsing quicklendx-contracts/src/bid.rs: while reading function `get_bids_by_status`: unclosed brace
```

This is **not** a scanner defect: in the pinned candidate commit the source file itself is malformed - `get_bids_by_status` opens `while idx < records.len() {` and never closes the loop before the next `let records = ...` statement (the same unclosed loop appears in `get_bids_by_investor`). A parser cannot build a function body from syntactically invalid Rust, so exit 2 with no verdict is the expected result. Per-file parse recovery remains the next-wave phase A item in `docs/design/v4-ast-analysis.md`.

## 7. Base-vs-base control scans and where the false positives went

All 19 valid pairs produced **0 findings** on their base-vs-base control scan (`self_scan_findings_count: 0` in `docs/field-reports/real-scans-v5-results.json`). The 74 v4 FPs were eliminated as follows:

- **59 same-name duplicate-pairing artifacts (OpenZeppelin).** Impl-block-aware pairing added in `55635d6`: each function carries its impl target (`Vault` for inherent impls, `Trait:Type` for trait impls) and `pair_candidate` prefers the same target. The baseline contract-trait method now pairs with the candidate contract-trait method, and the baseline storage helper with the candidate storage helper; none of the flagged pairs are mismatched across impl blocks any more. Result: 0 `entrypoint-visibility-changed` and 0 `auth-removed` findings in OpenZeppelin.
- **15 real helper changes misattributed to entrypoint rules.** `#[contractimpl]` gating (`is_entry_point`) removes all 15: 6 OpenZeppelin governor storage helpers, 2 Pactwright hashing helpers, 4 Reflector `cost.rs` helpers, 2 soroban-example-dapp `balance.rs` helpers and 1 soroban-examples `create_share_token` helper. None of them is inside a `#[contractimpl]` block. The scanner no longer emits entrypoint-rule findings for free helpers.

## 8. Blind spots and production-readiness notes in v5

1. **Still a text heuristic, not a `syn` AST.** Impl blocks, attributes and crates are recognised from sanitised source text (`extract_impls`, `preceded_by_contractimpl`, `crate_root_of`); macro-generated impls/entrypoints and unusual attribute syntax are opaque, and module paths / `pub use` re-exports are not resolved. G3 remains PARTIAL; phases B, D (module-path part), E (path-sensitive `require_auth` part), F and the `parse_warnings` schema/version part of G are still open.
2. **`#[contractimpl]` gating fallback.** If neither baseline nor candidate scanned tree contains any literal `#[contractimpl]` attribute, entrypoint rules fall back to the legacy `pub fn` rule (keeps synthetic fixtures and tests stable). A real project whose entrypoints are only macro-generated could therefore still see helper-rule noise or miss trait-impl entrypoints.
3. **Trait-impl methods are assumed to be entrypoints inside `#[contractimpl]`.** This matches Soroban's model (a `#[contractimpl]` trait impl exports its methods), but helper trait impls that are not meant as contract exports would be treated the same way.
4. **Crate-rename fallback is tree-wide.** When the baseline crate's `Cargo.toml` directory no longer exists in the candidate (the tradehub `pulse_token` -> `stellar_trade_token` case), move resolution falls back to searching the whole candidate tree. That keeps the rename resolved, but a post-rename tree could still hide a same-signature function in an unrelated crate.
5. **`storage-key-type-changed` message wording.** For `DataKey` the message renders the textual shape (`TokenA=0` vs `TokenA`); the underlying finding is correct (the explicit `u32` discriminant encoding changed to a `#[contracttype]` unit variant), but the wording is a heuristic rendering, not a decoded on-chain layout.
6. **Medium findings pass the standalone scan gate.** Seven of the eight pairs with findings exit 0 because all their TPs are medium; only soroban-examples exits 1 (six high findings). `guard policy init` writes `fail_on: "medium"`, which catches the rest; the default policy `fail_on` is `high`. The scanner classification itself is correct.
7. **Corpus size and negative auditing.** 20 pinned pairs (8 with findings) is a small sample; the 11 zero-finding pairs were audited on 2026-01-01 (9 true negatives, 2 false negatives, see `docs/verification/corpus-zero-finding-audit.md`).
8. **One pair still has no verdict.** QuickLendX's pinned candidate has a syntactically malformed `bid.rs`; per-file parse recovery is not implemented.
9. **No build, test, or on-chain verification.** Only source text and `git diff` were read. Storage-encoding impacts (`DataKey`, `VotesStorageKey`) are inferred from the source change, not from live contract state.
10. **Version stays 3.0.0 / unreleased.** No release, tag, prebuilt wasm or frozen evidence changed; the release binary `bin/guard.exe` in the repo is the v3.0.0 build, while this v5 run used the local release build of commit `55635d6` (SHA-256 above). The `guard 3.0.0` version string is unchanged by the freeze rule.

## 9. Reproduction

From the `proofgate` repository root in PowerShell:

```powershell
# 1) Confirm the scanner binary identity (after rebuilding from code commit 55635d6)
cargo build --release -p guard
.\target\release\guard.exe --version
Get-FileHash -Algorithm SHA256 .\target\release\guard.exe
# expected: guard 3.0.0
# expected SHA-256: 5e9527b55aa5f4e03be1ea1c2f8f6f659b01853167a198f5e48bc12ea0582c9f

# 2) Full corpus (all 20 pinned pairs) with base-vs-base control scans
# Default work dir: %TEMP%\opencode\corpus-v3 (override with --work-dir)
$env:PYTHONIOENCODING = 'utf-8'
python .\scripts\corpus-scan-v3.py --jobs 1 --self-scan
# expected: exit 1 because QuickLendX exits 2 (malformed source); 19 valid pairs
# (the harness prints a stale expected-SHA warning because it is unchanged from v3;
#  the scan itself is unaffected)

# 3) Direct scanner invocation on materialised trees (after --keep-trees)
.\target\release\guard.exe scan `
  --baseline  "$env:TEMP\opencode\corpus-v3\trees\Reflector-Network__reflector-contract\base" `
  --candidate "$env:TEMP\opencode\corpus-v3\trees\Reflector-Network__reflector-contract\cand" `
  --format json
```

Outputs land in `<work-dir>\results\<owner>__<repo>.json` (valid JSON reports), `<owner>__<repo>.stderr.txt`, `results\selfscan\<owner>__<repo>.json` (control scans), and `results\summary.json` (the latest full invocation has all 20 records). The committed evidence copy is [`docs/field-reports/real-scans-v5-results.json`](real-scans-v5-results.json), a verbatim copy of `results\summary.json` from the final v5 run. Because the harness is unchanged from v3, the evidence JSON keeps schema `proofgate-corpus-v3/1` and its fixed `note` field still refers to the v3 report; the manual TP/FP classification for this rerun is in this document, not in the JSON.

## 10. Deliverables

- [`docs/field-reports/real-scans-v5-results.json`](real-scans-v5-results.json) - committed consolidated raw results (schema `proofgate-corpus-v3/1`): all 20 repository records, raw findings, `report_digest` values and the QuickLendX failure record (manual TP/FP labels live in this report, not the JSON).
- [`docs/field-reports/real-scans-v5.md`](real-scans-v5.md) - this report.
- Code change under test: `crates/guard/src/scan.rs` + `crates/guard/tests/parser_props.rs` in commit `55635d6`.
- The frozen v3/v4 reports and results JSON, `guard 0.1.0` report and all other v1/v2/v3 evidence files were left untouched.

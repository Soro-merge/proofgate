# Corpus zero-finding audit — false-negative review of the 11 pass pairs (v5 corpus)

**Audit date:** 2026-01-01
**Auditor:** subagent session (manual diff inspection; no scanner code changed)
**Scope:** the 11 corpus pairs that completed with `ok: true`, verdict `pass` and **0 findings**
in the frozen v5 run (guard 3.0.0, binary SHA-256 `5e9527b55aa5f4e0…`).
**Question:** for each pair, does the baseline→candidate diff contain a *real upgrade hazard*
that the scanner's 10 rules missed?

> **Supersedes:** an earlier draft of this file (dated 2026-12-31) claimed "10 TN / 1 FN,
> all 11 audited" but (a) its table lists only 10 pairs — `Stellar-tradehub/stellar-trade-contracts`
> is absent, (b) it cites `zero-audit/*.rs.diff` files that do not exist anywhere in the repo,
> and (c) it classified `Stellar-Policy-Pay/contracts` as TRUE NEGATIVE. That classification is
> wrong (see §3.2 — it is a confirmed false negative). This rewrite re-verified every pair
> against the pinned corpus clones.

## 1. Counts (honest)

| Metric | Count |
| --- | --- |
| Pairs audited | **11 / 11** |
| True negatives (no detectable upgrade hazard missed) | **9** |
| False negatives (real upgrade hazard the scanner missed) | **2** |
| NOT AUDITED | **0** |

Miss rate on the zero-finding side: **2/11 ≈ 18%**. Both misses are hazards of the same class
the scanner's own `storage-key-type-changed` rule targets (persisted-data layout breakage), and
both are High severity by the scanner's own model — had either been detected, the pair verdict
would have flipped from `pass` to `fail`. v5's published "26 TP / 0 FP" precision claim is about
*findings* and is unaffected; this audit measures the *negative* side, which no prior report had
checked.

## 2. Method and sources (what was searched, what was run)

- **Pair list:** parsed `docs/field-reports/real-scans-v5-results.json` (committed frozen
  evidence) for entries with `ok: true` and `findings: []` → exactly 11 pairs, matching the list
  in `docs/field-reports/real-scans-v5.md:240`. All 11 show verdict `pass`, 0 findings, 0
  self-scan (control) findings.
- **Corpus:** the v5 harness clones live in `%TEMP%\opencode\corpus-v3\repos\<owner>__<repo>`
  (blobless clones of all 20 repos; per `scripts/corpus-scan-v3.py`). The extracted base/cand
  trees were deleted after the v5 run (`--keep-trees` not used); raw per-pair guard JSON is in
  `%TEMP%\opencode\corpus-v3\results\` and summarized in the committed evidence JSON.
- **Diffs:** for each pair I regenerated the real diff at the *recorded pinned SHAs*
  (`git -c diff.renames=false diff <base_sha>..<cand_sha>`, plus `--stat` and per-file
  `git show <sha>:<path>` reads) from those clones. Working copies of the diffs are in
  `%TEMP%\opencode\corpus-v3\zero-audit-diffs\` (scratch, not committed). Every verdict below
  is anchored to file:line at the recorded SHAs.
- **Scanner re-run (both false negatives):** re-materialized base/cand trees for
  `Stellar-Policy-Pay/contracts` (14/18 files) and `Kinlock-Org/kinlock-contracts` (88/105
  files) with `git archive` and ran the frozen `target/release/guard.exe` (SHA-256
  `5E9527B55AA5F4E03BE1EA1C2F8F6F659B01853167A198F5E48BC12EA0582C9F`, identical to the v5
  build). Both reproduce **verdict `pass`, 0 findings** on 2026-01-01 — the misses are current
  behavior of the frozen build, not stale evidence.
- **Rule coverage checked in source** (`crates/guard/src/scan.rs`, working tree; behavior
  confirmed by the re-runs above): `storage-key-drift` / `storage-key-type-changed` apply only
  to an enum literally named `DataKey` (`scan.rs:1742`, `scan.rs:1764`) and compare only the
  *immediate* payload shape string of variants present in both trees (`scan.rs:1768-1789`);
  non-`DataKey` enums are explicitly not payload-checked (test comment `scan.rs:2163`);
  `__constructor` is deliberately ignored for upgrade compatibility (`scan.rs:1539`, test
  `scan.rs:2213` "constructors must be ignored for upgrade compatibility"); appended-at-end enum
  variants and new entry points are deliberately compatible (`README.md:180-181`).
- **Not done:** the other 9 pairs were not re-scanned (their zero-finding result is taken from
  the committed frozen evidence JSON; their diffs were inspected manually, which is the audit
  question). Non-`.rs` files were reviewed at stat level only (hazards here are source-level by
  design). Scanner code and `DONE.md` were not modified.

## 3. Results table

Verdict key: **TRUE NEGATIVE** = zero findings was correct for the scanner's declared scope
(source-level upgrade hazards: unprotected upgrade, auth loss, `DataKey` drift/type change,
entry point removal/visibility/signature/type change, enum variant drift).
**FALSE NEGATIVE** = a real upgrade hazard exists that the scanner's rules should have caught
(or nearly should have) and did not.

| # | Pair | What changed | Verdict | Evidence (file + line @ SHA) | Recommended scanner improvement |
|---|------|--------------|---------|------------------------------|--------------------------------|
| 1 | `Kinlock-Org/kinlock-contracts` (a488b7a2→7b8125e7, bindings-v0.1.0→v0.2.0) | Persisted `Lock` struct field `payee_id` changed `BytesN<32>` → `Option<BytesN<32>>` (mid-life wire-format change); `LockCreated` event field changed the same way; new `create_direct_lock` entry point (additive); bugfix M1-35 tightens tranche/expiry check | **FALSE NEGATIVE** | `contracts/kinlock/src/types.rs:101` (base `BytesN<32>` vs cand `Option<BytesN<32>>`; `struct Lock` at :98 both trees); persisted under `DataKey::Lock(u64)` at `contracts/kinlock/src/storage.rs:26` (storage.rs identical in both trees); `STORAGE_VERSION = 1` unchanged (`contracts/kinlock/src/constants.rs:40` both trees) although the same file's comment (:38-39) says "An upgrade that changes the stored layout must bump this and migrate" — and no migration code exists in the tree; event: `contracts/kinlock/src/events.rs:46`; new entry point `contracts/kinlock/src/lib.rs:103`; M1-35 `contracts/kinlock/src/vault.rs:95-96` | Deep-compare `#[contracttype]` struct field lists for types reachable from storage keys: flag mid-struct field add/remove/reorder and `T`→`Option<T>` (or any shape) changes on persisted fields (extends `storage-key-type-changed` beyond the immediate variant payload string) |
| 2 | `Meet-hybrid/soroban-forge` (ebd7d89b→80144350) | Royalty-increase-delay feature: new `DataKey::IncreaseDelay`/`PendingIncrease` variants **appended at end** (discriminants preserved, stated in comments); new `PendingRoyalty` contracttype; new entry points `set_royalty_increase_delay` (collection-auth'd) / `get_royalty_increase_delay` / `get_pending_royalty` (read-only); new event; `Royalty` struct fields untouched (due increases are overlaid on a copy in `load_royalty`) | **TRUE NEGATIVE** | `crates/marketplace-royalties/src/lib.rs:781,784` (appended variants), `:579` (`PendingRoyalty`), `:1043-1051` (new entry point + `collection.require_auth()`); persisted `Royalty`/`Splits` structs unchanged in diff | None — appended variants and new auth'd entry points are deliberately compatible (`README.md:180`) |
| 3 | `Pactwright/Pactwright-contracts` (523caccf→d8cd1972) | Audit fix H-02/ADR-027: `pact_id`/`pact_id_preimage` **helpers** gain a leading `contract: &Address` param, binding pact IDs to a deployment; `open()` passes `env.current_contract_address()`; test vectors + `pact-sign` CLI updated. `open()` entry point signature unchanged; no storage/enum/auth change | **TRUE NEGATIVE** (with documented caveat) | `contracts/pact/src/hashing.rs:51-53,68-70` (helper signatures); call site `contracts/pact/src/lifecycle.rs:53`; no `#[contractimpl]` method touched | Optional Low informational rule: flag signature changes of pub helpers whose names/outputs feed derived identifiers or hashes (`*id*`, `*preimage*`) as "semantic drift — off-chain recomputation may break". Out of the 10-rule scope today; existing stored pacts keep their old IDs, so no on-chain decode breakage |
| 4 | `Stellar-Policy-Pay/contracts` (2178e739→1c286898) | Daily-budgets + CCTP-bridge + x402 feature: persisted `Policy` gains `daily_budget` **inserted mid-struct**; persisted `State` gains `messenger`, `day`, `daily_spent` **inserted mid-struct**; `State::load` is `.get(&StorageKey::State).unwrap()`; no migration, no storage-version key; `__constructor` gains a 6th param `messenger`; new `bridge_withdraw` entry point (owner-auth'd, additive); `VaultError` variants 13-16 appended (safe); `Snapshot` (entry-point return type) gains `day`/`daily_spent` mid-struct | **FALSE NEGATIVE** (most severe of the corpus) | Persisted layout: `stellar-vault/src/lib.rs:24` (`Policy.daily_budget` mid-struct; struct :21-29), `:94` (`State.messenger`), `:99-100` (`State.day`, `State.daily_spent`) @ 1c286898; stored under `StorageKey::State` (unit variant) `:84`, written `:131`; panic path `State::load` `:107-108` (`.unwrap()`); `StorageKey` enum (not named `DataKey`) `:83-87`, `Bridged` appended `:86`; `__constructor` 5→6 params: base `:205-211` @ 2178e739 vs cand `:257-264` @ 1c286898; `Snapshot` mid-insert `:41-42` (base Snapshot :28-37 has no day/daily_spent); no `migrat*` match anywhere in `stellar-vault/` @ 1c286898 | (a) Apply storage rules to any storage-key enum, not just one hardcoded as `DataKey` (`scan.rs:1742`); (b) deep field-list compare of `#[contracttype]` structs persisted under key variants (same fix as pair 1); (c) extend `entrypoint-type-changed` to deep shapes so mid-struct adds to entry-point param/return contracttypes are visible; (d) optional Low note when `__constructor` params change (fresh-deployment breakage; correctly *not* an upgrade hazard since constructors don't re-run on upgrade) |
| 5 | `Stellar-Sentinel/sentinel-contracts` (60eae202→60d51161) | Purely additive: read-only entry point `get_circuit_breaker_state()` + new `CircuitBreakerState` contracttype + test; reads existing `DataKey::Paused`/`GuardianPaused` | **TRUE NEGATIVE** | `src/lib.rs:604` (new entry point), `:56` (new struct) @ 60d51161; `src/test.rs` (test only) | None |
| 6 | `Stellar-tradehub/stellar-trade-contracts` (2dcdff25→fec1a7e8, "rebrand") | Crate rename `pulse_token` → `stellar_trade_token` with identical entry points (567-line file differs in exactly 10 lines: struct/impl rename `PULSETokenContract`→`StellarTradeTokenContract`, doc comments, and name/symbol *defaults* "PULSE"/"PLSE"→"Stellar Trade"/"STRD" used only via `unwrap_or_else` after a storage get — stored values win on existing deployments); `leaderboard`/`prediction_market` lib.rs changes are comments only (`INTERFACE_VERSION = 1` unchanged); `cross_contract_invariants` is a `#![cfg(test)]` harness; remaining ~324 files are test-snapshot JSON/docs/manifests | **TRUE NEGATIVE** | `stellar_trade_token/src/lib.rs:74` (renamed struct), `:90-91` (Name/Symbol stored at initialize), `:507-508,514-515` (defaults only apply when storage empty) @ fec1a7e8; `leaderboard/src/lib.rs:39` (`INTERFACE_VERSION: u32 = 1`, unchanged); token `DataKey` enum byte-identical (10-line content diff verified with `Compare-Object`); scanner's crate-scoped move resolution + whole-tree crate-rename fallback correctly treated the rename as a move, not a removal | None for on-chain hazards. Optional note: off-chain symbol change (PLSE→STRD) is an indexer/integration concern, not an upgrade hazard — document as known out-of-scope |
| 7 | `Trustless-Work/trustlesswork-smart-contract-stellar` (28ab6989→22a0b23f) | Security fix in a validator **helper** only: milestone status/evidence edits rejected once escrow `released`/`resolved` (+ tests). Error variants `EscrowAlreadyReleased`/`EscrowAlreadyResolved` already existed in the baseline (no error file in the diff) | **TRUE NEGATIVE** | `contracts/escrow/src/core/validators/milestone.rs:25-29` @ 22a0b23f; `contracts/escrow/src/tests/milestone.rs` (test only) | None — helper-only change, no entry point/ABI/storage touched |
| 8 | `axelarnetwork/axelar-amplifier-stellar` (de56e862→213994e0) | Purely additive: new `transfer_mintership` entry point (`#[when_not_paused]`, `minter.require_auth()`, explicit minter-role checks) + trait method appended + `ContractError` variants `NotMinter = 42`, `MinterAlreadyExists = 43` **appended with explicit discriminants** + tests | **TRUE NEGATIVE** | `contracts/stellar-interchain-token-service/src/contract.rs:560,566` @ 213994e0; `error.rs:44-45`; `interface.rs` trait method appended at end | None |
| 9 | `blend-capital/blend-contracts-v2` (b1ad8e75→c19abee5, PR #52) | Bugfix/boundary wave: `max_positions` check `<`→`<=` in both auction creators; `PoolBalance::convert_to_tokens`/`non_queued_tokens` drained-backstop edge fixes; **added** `reserve.require_action_allowed(Borrow)` in the flash-loan path (security hardening); one doc-comment line removed from `set_emissions_config`; `PoolConfig.max_positions` change is comment-only; rest is tests | **TRUE NEGATIVE** | `pool/src/pool/submit.rs:91` (added check; `pool/src/pool/submit.rs:87` pre-existing pool-level check) @ c19abee5; `pool/src/storage.rs:31` (comment-only); `pool/src/auctions/bad_debt_auction.rs` + `backstop_interest_auction.rs` (`<=` fixes); no storage layout, entry-point, or auth *removal* anywhere in the diff | None — hardening is additive; the scanner's `auth-added` rule targets entry-point `require_auth` changes and correctly stays quiet on an added reserve-status check |
| 10 | `script3/soroban-governor` (3bc8edad→a2ac6de8, v1.1.0→v1.1.1) | Arithmetic-precision fix in vote-threshold/quorum helpers (multiply-then-divide → divide-then-compare) + tests; signatures unchanged; remainder of the 7-file diff is docs/audit PDF/Cargo.lock | **TRUE NEGATIVE** | `contracts/governor/src/vote_count.rs:65,70-71` @ a2ac6de8 (`is_over_threshold` body; boundary rounding behavior changes by design — a semantic fix inside a stable ABI, not a storage/entry-point hazard) | None; boundary-rounding behavior drift is explicitly out of the 10-rule scope |
| 11 | `yieldstream-org/yieldstream-contract` (e3fbd27a→22e8533d) | **Entirely new** `contracts/vesting` crate: 15 files, 1,292 insertions, 0 deletions; no existing file modified except workspace `Cargo.toml`/`Cargo.lock` member addition. Nothing existing is upgraded, so there is no diff surface for upgrade hazards | **TRUE NEGATIVE** | `contracts/vesting/src/lib.rs:31,41,87,89,141,143` @ 22e8533d (new entry points `create_vesting`/`claim`/`clawback`, each with the right `require_auth`); stat shows all-new files | None — unchanged-file scoping + no-baseline-file handling is correct behavior for whole-crate additions |

## 4. The two false negatives in detail

### 4.1 `Kinlock-Org/kinlock-contracts` — persisted `Lock` wire-format change, no version bump, no migration

**The hazard.** `Lock` is a `#[contracttype]` struct persisted in **persistent storage** under
`DataKey::Lock(lock_id)` (`contracts/kinlock/src/storage.rs:26`, "Persistent: lock_id -> Lock").
Between the two release tags, `Lock.payee_id` changed from `BytesN<32>` to `Option<BytesN<32>>`
(`contracts/kinlock/src/types.rs:101` in both trees). `BytesN<32>` and `Option<BytesN<32>>` have
different ScVal/XDR representations (bytes vs. option/vec encoding), so a `Lock` value stored
under v0.1.0 cannot decode as the v0.2.0 struct: `storage::read_lock`
(`contracts/kinlock/src/storage.rs:149-150`, a plain `persistent().get(&DataKey::Lock(id))`)
returns `None`, and every path that touches an existing lock fails with `LockNotFound` —
`release` (`contracts/kinlock/src/vault.rs:211`), `refund` (`:298`), `bump_lock` (`:353`). For any
deployment that created locks under v0.1.0, **existing locks become unreleasable and
unrefundable after the upgrade** — funds are stranded. The repo's own convention
(`contracts/kinlock/src/constants.rs:38-40`: "An upgrade that changes the stored layout must bump
this and migrate") was not followed: `STORAGE_VERSION` stayed `1` and the tree contains no
migration code. The `LockCreated` event field changed shape the same way
(`contracts/kinlock/src/events.rs:46`), breaking off-chain event decoders.

**Why the scanner missed it.** `storage-key-type-changed` fires only when a `DataKey` variant
present in both trees changes its *immediate payload shape string* (`scan.rs:1764-1789`). Here
the variant is `Lock(u64)` in both trees — shape string `"u64"` — so the rule cannot fire, and no
rule ever inspects the fields of the `Lock` struct itself. Re-run of the frozen binary on
re-materialized trees (2026-01-01): `verdict=pass, findings=0` — miss confirmed.

**Caveats (honest).** The pair is a bindings release-tag bump; whether any production deployment
held locks at v0.1.0 is not verifiable from the corpus. The hazard class is real regardless: the
scanner's job is to flag exactly this shape of change so a human can check for stored data.
Severity is conditional on stored data existing; the miss is not.

### 4.2 `Stellar-Policy-Pay/contracts` — persisted `State`/`Policy` mid-struct field insertion bricks every existing vault

**The hazard.** The vault's whole state is one `#[contracttype]` struct `State` stored in
**instance storage** under `StorageKey::State` (`stellar-vault/src/lib.rs:84,131` @ 1c286898).
The candidate inserts fields **mid-struct**:

- `Policy.daily_budget: i128` between `per_payment_limit` and `weekly_budget` (`lib.rs:24`;
  struct `:21-29`),
- `State.messenger: Address` after `token` (`lib.rs:94`),
- `State.day: u64`, `State.daily_spent: i128` before `week` (`lib.rs:99-100`).

Soroban decodes contracttype structs positionally; the old encoded state has different field
count/order (base `State` has no `messenger`/`day`/`daily_spent`; base `Policy` has no
`daily_budget`). Decoding old bytes as the new struct fails — e.g. the new `messenger: Address`
lands on the old nested `policy` value — and `State::load` is
`env.storage().instance().get(&StorageKey::State).unwrap()` (`lib.rs:107-108`): the `unwrap()`
**panics**. Every state-loading entry point (`pay`, `snapshot`, pause/resume, executor ops, the
new `bridge_withdraw`) goes through `State::load`/`load_for_owner`, so **every existing vault is
bricked by the upgrade** — funds cannot move, and there is no migration and no storage-version
guard anywhere in `stellar-vault/` (verified by tree-wide search). The entry-point return type
`Snapshot` also gained `day`/`daily_spent` mid-struct (`lib.rs:41-42` vs base `:28-37`), breaking
off-chain positional decoders of the `snapshot()` result.

**Why the scanner missed it — three independent blind spots, all confirmed.**

1. **Enum-name hardcoding:** the storage rules only look at an enum literally named `DataKey`
   (`scan.rs:1742`). This contract's key enum is named `StorageKey`, so neither
   `storage-key-drift` nor `storage-key-type-changed` even examines it. (The `Bridged` variant
   *was* appended safely at `lib.rs:86`, so no drift finding was owed here — but a mid-list
   insertion into `StorageKey` would also pass silently.)
2. **No deep struct inspection:** even if the enum were named `DataKey`, the `State` variant is a
   unit variant (empty payload shape) in both trees, and the rules compare only the immediate
   payload shape string — the field lists of `State`/`Policy` are never read by any rule.
3. **Constructor ignored by design:** the only entry-point signature change is `__constructor`
   gaining `messenger` (base `lib.rs:205-211` → cand `lib.rs:257-264`). The scanner deliberately
   ignores constructors for upgrade compatibility (`scan.rs:1539`; test `scan.rs:2213`:
   "constructors must be ignored for upgrade compatibility") — correct for *upgrades* (Soroban
   does not re-run the constructor on `update_current_contract`), so this is in-scope behavior,
   not a miss; noted because it means constructor-only breaking changes pass silently for
   fresh deployments.

Re-run of the frozen binary on re-materialized trees (2026-01-01): `verdict=pass, findings=0` —
miss confirmed. The prior draft of this file called the pair TRUE NEGATIVE on the theory that
"the baseline had no bridge.rs/x402.rs, so there was nothing to diff"; that is wrong — `lib.rs`
was modified (+128/−39) and the scanner did compare it; the persisted-state layout change is a
real, High-class upgrade hazard.

## 5. Cross-cutting scanner improvements (priority order)

1. **Deep field-list compare for persisted contracttypes** (fixes both misses): for every
   `#[contracttype]` struct type reachable from a storage-key variant payload (or stored via
   `storage().get/set` with a key enum), diff the declared field list between trees; flag
   mid-struct field add/remove/reorder and any field type change (including `T` → `Option<T>`)
   as High. This is the single change that would have caught pairs 1 and 4.
2. **Stop hardcoding the enum name `DataKey`** (`scan.rs:1742`): apply storage-key rules to any
   `#[contracttype]` enum whose variants are used as storage keys (name-agnostic, or at minimum
   also `StorageKey`/`*Key`), since real repos pick their own name.
3. **Deep shapes for `entrypoint-type-changed`:** compare contracttype param/return types by
   field list, not just normalized type-name strings, so mid-struct adds to entry-point
   signatures/returns become visible (pair 4's `Snapshot`).
4. **Optional Low/informational rules** (clearly labeled, would not flip verdicts): `__constructor`
   param changes (fresh-deployment breakage); pub-helper signature changes that feed derived IDs
   or hashes (semantic drift, pair 3); off-chain-visible event/return shape changes (pair 6's
   symbol default is *not* one — stored values win — but a changed stored-value default path
   would be).

## 6. Disposition

- 9 of 11 zero-finding pairs are confirmed true negatives; the v5 pass verdicts stand for them.
- 2 of 11 are confirmed false negatives, both of the persisted-storage-layout class, both
  High-severity by the scanner's own model: `Kinlock-Org/kinlock-contracts` and
  `Stellar-Policy-Pay/contracts`. The published v5 claim should be read as: precision 26/26 on
  findings, **and a 2/11 miss rate on the zero-finding side for storage-layout hazards** until
  improvement 1 above lands.
- `DONE.md` (line ~128: "11 zero-finding corpus pairs were not manually audited for false
  negatives") and `docs/security/audit-readiness.md:128` still carry the pre-audit statement;
  they were intentionally **not** edited here (task scope forbade DONE.md; scanner code also
  untouched). Whoever owns those files should point them at this document.
- This audit changes no scanner behavior and adds no findings to the frozen v5 evidence; the
  frozen evidence JSON remains the record of the v5 run.
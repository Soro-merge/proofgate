# E4 — timelocked attester rotation: live testnet proof (2026-12-20)

Post-v1 item E4. Every command and output below was executed for real on
2026-12-19/20 against Stellar **testnet** (CLI `stellar 30.1.0`, ledger close ≈5s).
The design is `docs/design/attester-rotation-timelock.md`; the contract is the new
crate `contracts/registry-timelock` (registry v1 in `contracts/registry` is
untouched; the submitted spike contracts and records are unchanged).

## 1. Unit verification

- `cargo test -p registry-timelock` → **21 passed, 0 failed** (full design matrix:
  constructor invariants, unauthorized propose/approve/apply, duplicate approvals,
  apply-before-delay, re-proposal reset, rotation drop of removed receipts,
  lying-admin_id can only fail, v1-compatible gate behavior).
- `cargo test --workspace` → **42 passed** (16 CLI + 2 guarded + 3 registry + 21 registry-timelock).
- `cargo clippy --workspace --all-targets -- -D warnings` → exit 0. `cargo fmt --all -- --check` → exit 0.

## 2. Build, upload, deploy

`stellar contract build --package registry-timelock` → exit 0;
`target/wasm32v1-none/release/registry_timelock.wasm` (9132 bytes), SHA-256
`c34acd355945c5ebf9524b6dee6632339f6593b9f8b341c351f1e6f0cd2ab1ef` (committed at
`contracts/prebuilt/registry-timelock.wasm`, same hash).

Upload (tx `f35c44034884ee58f09084b6a32e0b8605f46e6dc560f89f8a47c8457f96ac51`,
https://stellar.expert/explorer/testnet/tx/f35c44034884ee58f09084b6a32e0b8605f46e6dc560f89f8a47c8457f96ac51)
returned wasm hash `c34acd355945c5ebf9524b6dee6632339f6593b9f8b341c351f1e6f0cd2ab1ef`.

Deploy with `rotation_delay_ledgers = 30` (scaled testnet value ~2.5 min; production
preset stays 17280):

```powershell
stellar contract deploy --wasm-hash c34acd355945c5ebf9524b6dee6632339f6593b9f8b341c351f1e6f0cd2ab1ef `
  --network testnet --source-account guard-admin -- `
  --admin GDJE3HMO2GU3SYDC6J2OOUWC22GPJN7JYYUOIIDVTPPWXK7YL3YTW7B5 `
  --a1 GAM5KRXVCNF26P5LHISEJ5KR5RKJ435FXJA2DMYN2T5XWNDQPWBI5ITV `
  --a2 GCCJHIUIZHHHMIFDFZZSAGHOFLC2BBTWAH5Q6ZXT72Q5HM3MTS2DTTF7 `
  --a3 GD66LCANUD4H4H73EHDCBKPJQRQV5DWTGUTXRJ6QIKX2DDXQIBUYRQ46 `
  --rotation_delay_ledgers 30
```
→ registry v2 `CACPYKCYVKXUQ7F6U2WGMBMFQAOEBSW6AAIL7LSNFPKYPIMDWK2AFLLJ`
(tx `52f9f4e6b18854e5207360322868611b8095ae716aa29c41357e457e3db1ba45`).

The **unmodified** guarded contract deployed against it with `delay_ledgers = 5`
→ `CBGP7YPOC3EJIM2JS3PYTI46NJYZIPHFOEFEYN7JVREKWWWEQURVOHKJ` (tx `9dd01d142c296fd9078200161130cb46624f71b2fbb213861d1b94425ffc8f3e`).

Live reads (verbatim): `rotation_delay()` → `30`; `attesters()` → the three original
keys; `pending_rotation()` → `null`.

## 3. 2-of-3 + 3-of-3 attestations (guard CLI, verdict pass)

| Attester | Tx | Returned |
| --- | --- | --- |
| attester1 | `6bd23f13abd2dd74c692778d6a1f5557406f657c7fd54df35fb3997c38e89d82` | 1 |
| attester2 | `45f3c97317e4fbf23bcf53c503e09a4227cf2ad85fbe4e9bc5f9280cb78d4d40` | 2 |
| attester3 | `bf90ef85c265fb61285265b9d2cc3367b48dfd125d1f8241aab262167a3c485e` | 3 |

Quorum reads (verbatim): `passing_count` → `3`; `upgrade_allowed(...,2)` → `[true,6340274]`;
`upgrade_allowed(...,3)` → `[true,6340276]`.

## 4. Rotation round 1 (authorized path)

Newcomer key generated + funded via friendbot:
`GA43NHSSGV4DZK5RCNZ6GPBCCUM77TVRQJNJ7GA7UEPMG3RXJAL3T7HL` (alias `e4-newcomer`,
balance 10000 XLM). Rotation keeps a1+a2, seats the newcomer, removes attester3.

1. **Propose** by attester1 (tx `0c1077363a5846dc77b24e022b8b1ba81ef347c9de8393bccc6729b242813aa8`)
   returned the request verbatim: approvals `[a1]`, proposed_ledger `6340535`.
2. **Approve** by attester2 (tx `d0d2448a81d7bab600c71ad2170dea149f48da82980388a32584375688a26098`)
   returned `2`. `pending_rotation()` showed both approvals.
3. **Apply before delay** at ledger `6340558` (< `6340535 + 30 = 6340565`):
   ```
   ❌ error: transaction simulation failed: HostError: Error(WasmVm, InvalidAction)
   Error(WasmVm, InvalidAction): [VM call trapped: UnreachableCodeReached, apply_rotation]
   exit=1   (no transaction submitted)
   ```
4. Watcher reached ledger `6340578` (2026-12-20T00:29:06Z). **Apply** then succeeded
   (tx `0dcad01f72b968a361787314a6b0f145fb9ba75089c73d0607179f604c6da027`, exit 0).

## 5. Post-rotation state (all verbatim)

| Read | Result | Meaning |
| --- | --- | --- |
| `attesters()` | `[a1, a2, newcomer]` | allowlist rotated |
| `pending_rotation()` | `null` | request cleared |
| `passing_count` | `2` | attester3's receipt **no longer counts** (T5) |
| `receipt_count` | `3` | receipts are history; nothing deleted |
| `upgrade_allowed(...,3)` | `[false,0]` | old 3-of-3 quorum did not survive the rotation |
| `upgrade_allowed(...,2)` | `[true,6340274]` | surviving attesters still reach 2-of-3 |

## 6. End-to-end gate with the v2 registry

`guarded.upgrade(candidate_hash)` on the **unmodified** guarded contract pointed at the
v2 registry succeeded (tx `9be3383bae674232749c85a2e4697bce774f5c976e60d08a2ef849addcc3f50d`,
exit 0); `version()` → `2`.

Negative checks after rotation:
- attest by the **removed** attester3 → refused (`UnreachableCodeReached, attest`, exit 1, no tx);
- attest by the **newcomer** for the already-full `(guarded, candidate)` list → refused
  (`attestation list full` rule, exit 1, no tx) — expected;
- attest by the **newcomer** for a fresh artifact (the registry-timelock wasm hash) →
  accepted, returned `1` (tx `3baf5368ad305449a59f1e9d5a4c8a35d86b798ecffc37d3aae45c82dedf7fef`).

## 7. What this proves / does not prove

- **Proven (live):** 2-of-3 attester rotation with a real on-chain timelock — unauthorized
  callers rejected, apply refused before `proposed_ledger + 30`, accepted after; rotated-out
  key's receipts stop counting; receipts history preserved; the unmodified guarded contract
  keeps working end-to-end with the v2 registry.
- **Not claimed:** v2 survives a 2-of-3 key compromise (rotation authority equals quorum
  authority by design; the timelock gives observers a window, not a veto). See design doc
  section 2 (T3) and section 6.
- **Not claimed:** a mainnet deployment. `deployments/presets/production.json` gains the
  v2 registry entry with `rotation_delay_ledgers: 17280` as configuration only.
- The submitted v1 spike (registry `CBEQFVNL…`, guarded `CDUQ4WEW…`, delay 1) is untouched.

## 8. Reproduce it yourself

1. `stellar contract invoke --id CACPYKCYVKXUQ7F6U2WGMBMFQAOEBSW6AAIL7LSNFPKYPIMDWK2AFLLJ --source-account <identity> --network testnet -- attesters` → the rotated set.
2. `stellar contract invoke --id CACPYKCYVKXUQ7F6U2WGMBMFQAOEBSW6AAIL7LSNFPKYPIMDWK2AFLLJ --source-account <identity> --network testnet -- rotation_delay` → `30`.
3. Open https://stellar.expert/explorer/testnet/tx/0dcad01f72b968a361787314a6b0f145fb9ba75089c73d0607179f604c6da027 (apply) and `0c107736…`/`d0d2448a…` (propose/approve).
4. `cargo test -p registry-timelock` locally for the 21 unit tests.

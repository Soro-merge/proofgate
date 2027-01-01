# Prebuilt wasm artifacts â€” v3 hardening (G5 addendum)

These two wasm files are the **additive** v3.0.0 hardening candidates described in
[`docs/design/v5-registry-hardening.md`](../../docs/design/v5-registry-hardening.md).
They are stored separately from the frozen v1/v2 artifacts in
[`contracts/prebuilt/`](../prebuilt) and do **not** replace them.

| Artifact | Size | SHA-256 |
| --- | --- | --- |
| `registry-hardened.wasm` | 15,153 bytes | `dcf9d98cb2515b9debbc9e3e2183130257683d13f872416367b25c7b83dcc7c2` |
| `guarded-v2.wasm` | 2,879 bytes | `1e97cd38c06f9dc4b76e4592ad692d8dc4022516a1735c3b6947efaa1271a33d` |

## How these were built

- Source: `contracts/registry-hardened` and `contracts/guarded-v2`
- Toolchain: `rustc 1.100.1`, `soroban-sdk 29.0.1`, target `wasm32v1-none`
- Builder: `stellar 30.1.0` (`stellar contract build` in each contract directory),
  release profile, Soroban SDK optimize step enabled by the CLI
- Date: 2026-12-31

`registry-hardened` exposes its constructor plus 20 public functions:
`version`, `admin`, `attesters`, `guardians`, `rotation_delay`,
`pending_rotation`, `receipts`, `receipts_page`, `receipt_count`, `attest`,
`attest_bound`, `passing_count`, `passing_count_bound`, `upgrade_allowed`,
`upgrade_allowed_bound`, `upgrade_allowed_for`, `retract_failed`, `propose_rotation`,
`approve_rotation`, `apply_rotation`. `guarded-v2` exposes `__constructor`,
`version`, `admin`, `registry`, `delay_ledgers`, `min_quorum` and `upgrade`.

The no-admin entrypoints are `attest_bound`, `passing_count_bound` and
`upgrade_allowed_bound`. The original names `attest`, `passing_count` and
`upgrade_allowed` stay as compatibility shims with their original arity: they
read the target contract's own `admin()` and abort if the supplied `admin_id`
does not match. `guarded-v2` calls `upgrade_allowed_for(contract_id, wasm_hash,
admin_id, min_quorum)` passing its own stored admin, avoiding the Soroban
contract re-entry error that occurred with `upgrade_allowed_bound`.

## Status

- Unit-tested in the workspace (`registry-hardened`: 43 tests; `guarded-v2`:
  11 tests, using a local `MockRegistry`). Workspace total at the merge commit:
  236 executed tests, 0 failed.
- **Deployed to Stellar testnet** at the addresses recorded in
  [`deployments/testnet-v3.json`](../../deployments/testnet-v3.json).
- The frozen `contracts/prebuilt/*` files (v1/v2) were not modified and
  remain in their original locations.


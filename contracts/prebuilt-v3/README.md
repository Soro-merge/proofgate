# Prebuilt wasm artifacts â€” v3 hardening (G5 addendum)

These two wasm files are the **additive** v3.0.0 hardening candidates described in
[`docs/design/v5-registry-hardening.md`](../../docs/design/v5-registry-hardening.md).
They are stored separately from the frozen v1/v2 artifacts in
[`contracts/prebuilt/`](../prebuilt) and do **not** replace them.

| Artifact | Size | SHA-256 |
| --- | --- | --- |
| `registry-hardened.wasm` | 13,939 bytes | `bbe821948b2fadba3184caf4e3ca73d90b1fb7af83f0ce70f8b415c87c9847f4` |
| `guarded-v2.wasm` | 2,768 bytes | `76f5a6816ceeefcad2a6307db3f112f2ff5be2f04a0def88af15150042521a98` |

## How these were built

- Source: `contracts/registry-hardened` and `contracts/guarded-v2`
- Toolchain: `rustc 1.100.1`, `soroban-sdk 29.0.1`, target `wasm32v1-none`
- Builder: `stellar 30.1.0` (`stellar contract build` in each contract directory),
  release profile, Soroban SDK optimize step enabled by the CLI
- Date: 2026-12-29

`registry-hardened` exposes its constructor plus 19 public functions:
`version`, `admin`, `attesters`, `guardians`, `rotation_delay`,
`pending_rotation`, `receipts`, `receipts_page`, `receipt_count`, `attest`,
`attest_bound`, `passing_count`, `passing_count_bound`, `upgrade_allowed`,
`upgrade_allowed_bound`, `retract_failed`, `propose_rotation`,
`approve_rotation`, `apply_rotation`. `guarded-v2` exposes `__constructor`,
`version`, `admin`, `registry`, `delay_ledgers`, `min_quorum` and `upgrade`.

The no-admin entrypoints are `attest_bound`, `passing_count_bound` and
`upgrade_allowed_bound`. The original names `attest`, `passing_count` and
`upgrade_allowed` stay as compatibility shims with their original arity: they
read the target contract's own `admin()` and abort if the supplied `admin_id`
does not match. `guarded-v2` calls `upgrade_allowed_bound`, so no caller-supplied
admin is trusted on the guarded path.

## Status

- Unit-tested in the workspace (`registry-hardened`: 42 tests; `guarded-v2`:
  11 tests, using a local `MockRegistry`). Workspace total at the merge commit:
  222 executed tests, 0 failed.
- **Not deployed to testnet or mainnet.** The shipped testnet registry/guarded
  deployment in [`deployments/testnet.json`](../../deployments/testnet.json) is
  unchanged and still points at the frozen v1/v2 wasms.
- The frozen `contracts/prebuilt/*` files were not modified.


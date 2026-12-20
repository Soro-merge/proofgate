# Deployment presets

A deployment preset records the constructor policy inputs for a new Proofgate
deployment. Changing the review window or attester policy needs **no contract
code change**: `delay_ledgers` and the three attester addresses are constructor
inputs.

## `production.json`

The production preset sets `delay_ledgers = 17280`. Stellar targets a 5-second
ledger close, so 17280 ledgers is approximately **24 hours** between the ledger
where the 2-of-3 quorum forms and the earliest ledger at which `upgrade()` is
accepted (`current_ledger >= quorum_ledger + delay_ledgers`).

- Quorum: 2-of-3 allowlisted attesters; the allowlist is immutable at registry
  construction and the guarded contract's admin cannot attest its own upgrade
  (`attester != admin_id`).
- `production.json` is a configuration definition, **not** a mainnet
  deployment claim. The repository has not deployed these contracts to mainnet.
- Before a real mainnet deployment, rebuild the wasm files from a reviewed
  commit, re-hash them and update the hashes in the preset.

## How the preset is used

Deploy a registry and a guarded contract using the constructor inputs in the
preset, e.g. (testnet values shown for shape):

```bash
stellar contract deploy --wasm-hash 7543179791247f6a29408a26a86bde6f906de6a8cfb7c18329a7ef7597301162 \
  --network testnet --source-account guard-admin -- \
  --admin <ADMIN_ADDRESS> --a1 <ATTESTER1> --a2 <ATTESTER2> --a3 <ATTESTER3>

stellar contract deploy --wasm-hash 368da719611f656639bcd9d95c79ea72bbc2cff5681fc28197380995c4c62b78 \
  --network testnet --source-account guard-admin -- \
  --admin <ADMIN_ADDRESS> --registry <REGISTRY_CONTRACT_ID> --delay_ledgers <LEDGERS_FROM_PRESET>
```

The guarded contract reads `delay_ledgers` from instance storage and enforces it
in `upgrade()`.

## Registry choice: immutable (v1) vs rotatable (v2)

Two registry options ship with the repo:

- **`contracts/registry` (v1)** — allowlist pinned forever at construction. Simplest trust
  story; a lost attester key cannot be removed.
- **`contracts/registry-timelock` (v2)** — same gate interface (`attest`, `passing_count`,
  `upgrade_allowed`, `receipt_count`), plus timelocked rotation: only current attesters can
  propose/approve/apply, 2-of-3 approvals required, new sets cannot include the guarded
  contract's admin, and a rotated-out key's old receipts stop counting toward quorum.
  Production rotation delay: `17280` ledgers (~24h). Live proof:
  `docs/verification/e4-attester-rotation-proof.md`. Design + threat model:
  `docs/design/attester-rotation-timelock.md`.

Both registries work with the same guarded contract binary — point its
`registry` constructor argument at whichever you deploy.

## Live enforcement proof (testnet, post-v1 E3)

A new testnet deployment used `delay_ledgers = 60` (~5 minutes at 5s/ledger) so
the before/after window could be observed live:

| What | Value |
| --- | --- |
| Registry | `CBKMCGJXHXY4PMY2PCKYZ2DNHUL7QZE5GEW3RKMDH272NE475ODBTAGB` |
| Guarded (v1 -> v2) | `CALBINRGMOEVMCULS375X7UUD5MLYG44SPH5CWR7ZX7OVHJEW262QIQW` |
| Review delay | `60` ledgers |
| Deployment record | `deployments/testnet-delay-proof.json` |
| Evidence | `docs/verification/e3-testnet-delay-proof.md` |

The originally submitted `v1.0.0-hackathon` testnet spike (`delay_ledgers = 1`,
`deployments/testnet.json`, `docs/evidence/testnet.md`) was not modified.

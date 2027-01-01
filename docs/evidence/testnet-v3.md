# Testnet evidence — registry-hardened v3 + guarded-v2 (live, 2026-12-31)

Network: Stellar testnet. CLI: `stellar 30.1.0`. Every command below was executed
for real; transaction hashes are public and queryable. The frozen v1/v2
deployment record (`deployments/testnet.json`) and `contracts/prebuilt/*` were
not modified.

## Final deployed contracts

| Contract | Address | Wasm hash |
| --- | --- | --- |
| `registry-hardened` | `CDINC6JF6JAIAAQDXIPTX3XGVSJ7CCFAJLYLVXXKY3XA4JIINWCKL3RM` | `dcf9d98cb2515b9debbc9e3e2183130257683d13f872416367b25c7b83dcc7c2` |
| `guarded-v2` (proof contract, upgraded to candidate by tx `32034812…`) | `CBL24H4MXZWOTCRD4D7LLPPMIJOR7PNNQEYULRF4WFUQ63RWINXMKJNC` | `1e97cd38c06f9dc4b76e4592ad692d8dc4022516a1735c3b6947efaa1271a33d` |
| `guarded-v2` (active v3 instance) | `CBFV3DBEMFUBJ3XGPQKW27GSWKE2ZERNG2H57ODEGZC44WF2GGXA2YAK` | `1e97cd38c06f9dc4b76e4592ad692d8dc4022516a1735c3b6947efaa1271a33d` |
| Upgrade target (candidate) | n/a (wasm only) | `69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51` |

Policy: 2-of-3 attester quorum, separate 2-of-3 guardian rotation authority,
admin excluded from attesting, `delay_ledgers = 60` (≈5 min on testnet),
`rotation_delay_ledgers = 30`.

## Transactions

| What | Hash | Link |
| --- | --- | --- |
| Upload registry-hardened wasm | `e0e08050ebaf71eb8df77343e2aac06eb4ff7c1208143041ce4f79ea50b0b7de` | https://stellar.expert/explorer/testnet/tx/e0e08050ebaf71eb8df77343e2aac06eb4ff7c1208143041ce4f79ea50b0b7de |
| Upload guarded-v2 wasm | `f03cfa2d3fb6ffb53c8356ac99218ad9b1a2ec8d76a7340a264857f5b0aaa694` | https://stellar.expert/explorer/testnet/tx/f03cfa2d3fb6ffb53c8356ac99218ad9b1a2ec8d76a7340a264857f5b0aaa694 |
| Deploy registry-hardened | `ba378b5ece18455d81c5e9e5c7fb6d57baecf1fac8df1021498c1aa68436f0e6` | https://stellar.expert/explorer/testnet/tx/ba378b5ece18455d81c5e9e5c7fb6d57baecf1fac8df1021498c1aa68436f0e6 |
| Deploy guarded-v2 | `63d6dbeb06358a60149fc59558960ce308aaf1d403c208d1423b1762cca419b0` | https://stellar.expert/explorer/testnet/tx/63d6dbeb06358a60149fc59558960ce308aaf1d403c208d1423b1762cca419b0 |
| Attestation 1 (quorum 1/2) | `04aa1beac70de6003ad5790e21bfd00eb911627f2c2339a7ae5aff47ac69f337` | https://stellar.expert/explorer/testnet/tx/04aa1beac70de6003ad5790e21bfd00eb911627f2c2339a7ae5aff47ac69f337 |
| Attestation 2 (quorum 2/2) | `37bea2ec8eddb1445ce55482db61d3e0cc822410b69800ba6a4b9cb9292e5045` | https://stellar.expert/explorer/testnet/tx/37bea2ec8eddb1445ce55482db61d3e0cc822410b69800ba6a4b9cb9292e5045 |
| Gate check (`upgrade_allowed_bound`) | `e5b7eef62a3a0c6f985840a818c6939a6bcbf385ac218a4bab036926fb575033` | https://stellar.expert/explorer/testnet/tx/e5b7eef62a3a0c6f985840a818c6939a6bcbf385ac218a4bab036926fb575033 |
| Allowed upgrade (admin) | `32034812dad49504b447a39abaae5d342268bf465c84896a034579f5132c86ab` | https://stellar.expert/explorer/testnet/tx/32034812dad49504b447a39abaae5d342268bf465c84896a034579f5132c86ab |
| Deploy active v3 guarded-v2 instance | `5d16a16e27839b0cb3b3d4acd8a3c3a2fc2ed41cb2d74df79628d107a3f9c3fd` | https://stellar.expert/explorer/testnet/tx/5d16a16e27839b0cb3b3d4acd8a3c3a2fc2ed41cb2d74df79628d107a3f9c3fd |

## What was verified live

1. **Unattested upgrade is refused.** Invoking `guarded-v2.upgrade` with the
   candidate wasm hash before any attestation failed in simulation with
   `HostError: Error(WasmVm, InvalidAction): [VM call trapped:
   UnreachableCodeReached, upgrade]`. No transaction was submitted.
2. **Quorum is reached at 2-of-3.** `attest_bound` by `guard-attester1`
   (tx `04aa1bea…`, ledger `6538347`) returned 1; `attest_bound` by
   `guard-attester2` (tx `37bea2ec…`, ledger `6538364`) returned 2.
   `passing_count_bound` returned 2. No caller-supplied `admin_id` was used.
3. **Gate check reports quorum + ledger.** `upgrade_allowed_bound` returned
   `[true, 6538364]` and emitted `UpgradeAllowed` (tx `e5b7eef6…`).
4. **Review delay is enforced and then satisfied.** Earliest allowed upgrade
   ledger is `6538364 + 60 = 6538424`. The admin upgrade tx `32034812…`
   succeeded at ledger `6538437` (Horizon: `successful=true`), and the registry
   emitted `UpgradeAllowed` during the guarded upgrade call.
5. **Re-entry fix works live.** The first 2026-12-31 deployment
   (`CBB4BCRY…` / `CCR6ZQR6…`, wasm hashes `bbe82194…` / `76f5a681…`) failed
   the live upgrade simulation with `Contract re-entry is not allowed`: the
   guarded contract called `upgrade_allowed_bound`, which called back into
   `guarded-v2.admin()`. The rebuilt pair uses `upgrade_allowed_for`, with the
   guarded contract passing the admin from its own storage. The final pair
   above is the fixed build. The superseded addresses and hashes are recorded
   honestly in `deployments/testnet-v3.json`.

## Reproduce

```powershell
$s = "C:\Program Files (x86)\Stellar CLI\stellar.exe"
$reg = "CDINC6JF6JAIAAQDXIPTX3XGVSJ7CCFAJLYLVXXKY3XA4JIINWCKL3RM"
# Active v3 guarded-v2 instance (still running the v3 wasm after the proof upgrade):
$g   = "CBFV3DBEMFUBJ3XGPQKW27GSWKE2ZERNG2H57ODEGZC44WF2GGXA2YAK"
$h   = "69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51"

# read-only checks against the active instance
& $s contract invoke --id $reg --source-account guard-admin --network testnet -- passing_count_bound --contract_id $g --wasm_hash $h
& $s contract invoke --id $reg --source-account guard-admin --network testnet -- upgrade_allowed_bound --contract_id $g --wasm_hash $h --min_quorum 2
```

The proof contract `CBL24H4MXZWOTCRD4D7LLPPMIJOR7PNNQEYULRF4WFUQ63RWINXMKJNC`
was upgraded to the frozen candidate wasm by tx
`32034812dad49504b447a39abaae5d342268bf465c84896a034579f5132c86ab`; its stored
receipts and quorum proof remain on-chain, but its running code is the candidate
wasm. The active `CBFV3DBEMFUBJ3XGPQKW27GSWKE2ZERNG2H57ODEGZC44WF2GGXA2YAK`
instance runs the v3 `guarded-v2` wasm and is the address for new checks.

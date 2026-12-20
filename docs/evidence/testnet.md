# Testnet evidence (verified live, 2026-12-16/17)

Network: Stellar testnet. CLI: `stellar 30.1.0`. All commands below were actually executed;
transaction hashes are real and publicly queryable.

## Contracts

| Contract | Address | Wasm hash |
| --- | --- | --- |
| Registry (attestation quorum) | `CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX` | `7543179791247f6a29408a26a86bde6f906de6a8cfb7c18329a7ef7597301162` |
| Guarded v1 -> v2 | `CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F` | v1 `368da719611f656639bcd9d95c79ea72bbc2cff5681fc28197380995c4c62b78` |
| Candidate v2 (uploaded) | n/a (wasm only) | `69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51` |

Policy: 2-of-3 attester quorum, immutable attester allowlist, contract admin excluded from its own
quorum, review delay of 1 ledger (spike value; production would use a real window).

## Transactions

| What | Hash | Link |
| --- | --- | --- |
| Registry deploy | `978232c4903457d5555321e86867bf6ce6ff9d815e21e2b12138e26f0e8b112a` | https://stellar.expert/explorer/testnet/tx/978232c4903457d5555321e86867bf6ce6ff9d815e21e2b12138e26f0e8b112a |
| Guarded deploy | `c86bf8c3cbdeb210be0f38a35654dc58919e85cb29e935b7881d6dadc314466a` | https://stellar.expert/explorer/testnet/tx/c86bf8c3cbdeb210be0f38a35654dc58919e85cb29e935b7881d6dadc314466a |
| Candidate wasm upload | `404dfa341b616c30551d54b13a22a9b42887917045d8a861fe91282279d7e083` | https://stellar.expert/explorer/testnet/tx/404dfa341b616c30551d54b13a22a9b42887917045d8a861fe91282279d7e083 |
| Attestation 1 (attester1) | `4bf9df74b046522e6ca12843da1503ee53c7167617f7fa27ff5b2882abccacb2` | https://stellar.expert/explorer/testnet/tx/4bf9df74b046522e6ca12843da1503ee53c7167617f7fa27ff5b2882abccacb2 |
| Attestation 2 (attester2) | `2c9b6d2e241a94fe8cc7c148d1c9078b12f5715125eed94f03f6a5fc8e0f654f` | https://stellar.expert/explorer/testnet/tx/2c9b6d2e241a94fe8cc7c148d1c9078b12f5715125eed94f03f6a5fc8e0f654f |
| Attestation 3 (attester3, broadcast by the `guard` CLI) | `1a0133b1d3b10f5a2c37560298b9785e6ae5fae9ac9b02e9bb18e1c28e6d0d6e` | https://stellar.expert/explorer/testnet/tx/1a0133b1d3b10f5a2c37560298b9785e6ae5fae9ac9b02e9bb18e1c28e6d0d6e |
| Successful guarded upgrade | `cf4de2506acaf86ad4a3416dcb6e65bfd9f30e6b94b3218b50c85abca5d75978` | https://stellar.expert/explorer/testnet/tx/cf4de2506acaf86ad4a3416dcb6e65bfd9f30e6b94b3218b50c85abca5d75978 |

## Blocked and forged paths (no transaction exists by design)

- **Unattested upgrade:** `stellar contract invoke -- upgrade` fails in simulation with
  `UnreachableCodeReached`. Because simulation fails, nothing is submitted, so there is no tx hash.
  Reproduce: `bash scripts/reproduce-blocked-upgrade.sh` (or `.ps1`). Executed and confirmed.
- **Self-attestation (admin attesting its own upgrade):** rejected in `attest` with
  `UnreachableCodeReached` (rule `attester != admin_id`).
- **Non-allowlisted attester:** rejected with `UnreachableCodeReached` (rule `attester not on allowlist`).

## Live reads after the upgrade (re-run 2026-12-17)

```
guarded.version()      -> 2
guarded.delay_ledgers() -> 1
registry.passing_count(guarded, candidate_hash, admin) -> 2   (before attestation 3)
attestation 3 broadcast by `guard attest --broadcast`          -> passing_count 3
```

## How to check this yourself without trusting us

1. Open any link above on stellar.expert and confirm the operation and status.
2. `stellar contract invoke --id CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F \
     --source-account <any funded testnet identity> --network testnet -- version` -> `2`.
3. `stellar contract invoke --id CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX \
     --source-account <identity> --network testnet -- passing_count \
     --contract_id CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F \
     --wasm_hash 69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51 \
     --admin_id GDJE3HMO2GU3SYDC6J2OOUWC22GPJN7JYYUOIIDVTPPWXK7YL3YTW7B5` -> `3`.
4. Run `bash scripts/reproduce-blocked-upgrade.sh` and watch the upgrade be refused.
5. Run `bash scripts/demo.sh` and watch a tampered receipt fail verification.

Identities used (public keys only): admin `GDJE3HMO2GU3SYDC6J2OOUWC22GPJN7JYYUOIIDVTPPWXK7YL3YTW7B5`,
attesters `GAM5KRXVCNF26P5LHISEJ5KR5RKJ435FXJA2DMYN2T5XWNDQPWBI5ITV`,
`GCCJHIUIZHHHMIFDFZZSAGHOFLC2BBTWAH5Q6ZXT72Q5HM3MTS2DTTF7`,
`GD66LCANUD4H4H73EHDCBKPJQRQV5DWTGUTXRJ6QIKX2DDXQIBUYRQ46`.
Secret keys live only in this machine's Stellar CLI identity store and are never committed.

## Post-v1 E3 addendum (2026-12-19, new deployment — this page's records unchanged)

A separate review-delay proof deployment was added after the v1 submission:
registry `CBKMCGJXHXY4PMY2PCKYZ2DNHUL7QZE5GEW3RKMDH272NE475ODBTAGB`, guarded
`CALBINRGMOEVMCULS375X7UUD5MLYG44SPH5CWR7ZX7OVHJEW262QIQW` with
`delay_ledgers = 60`. The upgrade was refused at ledger `6337309` (quorum met at
`6337305`, earliest `6337365`) and accepted at ledger `6337644` (tx
`4ab8dd5f308f04f9412b174ed66b54ed4f78d232b503baf9e76f10c3323b13d4`); version is
now `2`. Full evidence: `docs/verification/e3-testnet-delay-proof.md`, record
`deployments/testnet-delay-proof.json`, production preset
`deployments/presets/production.json` (17280 ledgers ≈24h, configuration only).
The v1 spike records above are untouched.

## Post-v1 E4 addendum (2026-12-20, new deployment — this page's records unchanged)

Timelocked attester rotation was proven live on a NEW registry (v2,
`contracts/registry-timelock`, wasm `c34acd35…ab1ef`):
`CACPYKCYVKXUQ7F6U2WGMBMFQAOEBSW6AAIL7LSNFPKYPIMDWK2AFLLJ` with
`rotation_delay_ledgers = 30`, plus the unmodified guarded contract
`CBGP7YPOC3EJIM2JS3PYTI46NJYZIPHFOEFEYN7JVREKWWWEQURVOHKJ` pointed at it. A
2-of-3-approved rotation (propose tx `0c107736…`, approve tx `d0d2448a…`) was
refused at ledger `6340558` before the timelock and accepted at `6340578`
(apply tx `0dcad01f…`); the rotated-out key's receipts stopped counting
(passing_count 3 → 2, receipt_count stayed 3), and the guarded upgrade still
worked end-to-end (tx `9be3383b…`, version 2). Full evidence:
`docs/verification/e4-attester-rotation-proof.md`, record
`deployments/testnet-rotation-proof.json`.

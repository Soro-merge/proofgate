# E3 — production review-delay preset and live testnet proof (2026-12-19)

Post-v1 item E3. Every command and output below was executed for real on
2026-12-19 against Stellar **testnet** (CLI `stellar 30.1.0`, ledger close ≈5s).
Nothing here is projected; the production preset itself is configuration only
and was **not** deployed to mainnet.

Scope guard: the submitted `v1.0.0-hackathon` spike (delay `1`, registry
`CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX`, guarded
`CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F`,
`deployments/testnet.json`) was **not modified**. E3 deploys **new** contract
instances.

## 1. Production preset (configuration artifact)

`deployments/presets/production.json` defines the production review-delay
preset: `delay_ledgers = 17280` (≈24h at Stellar's 5-second target ledger
close), 2-of-3 immutable attester quorum, admin excluded from its own quorum.
It contains the exact `stellar contract deploy` command shapes for a future
mainnet deployment. `deployments/presets/README.md` explains the preset and how
the delay is enforced. No contract code changed — the delay is a constructor
argument.

## 2. New testnet deployment (delay_ledgers = 60)

Wasm hashes were verified locally before deploying; all three prebuilt files
match the hashes already installed on testnet, so no new upload was needed:

```
7543179791247f6a29408a26a86bde6f906de6a8cfb7c18329a7ef7597301162  registry.wasm
368da719611f656639bcd9d95c79ea72bbc2cff5681fc28197380995c4c62b78  guarded.wasm
69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51  candidate.wasm
```

Latest ledger before the registry deploy: `6337292` (closed 2026-12-19T19:55:16Z).

```powershell
stellar contract deploy --wasm-hash 7543179791247f6a29408a26a86bde6f906de6a8cfb7c18329a7ef7597301162 `
  --network testnet --source-account guard-admin -- `
  --admin GDJE3HMO2GU3SYDC6J2OOUWC22GPJN7JYYUOIIDVTPPWXK7YL3YTW7B5 `
  --a1 GAM5KRXVCNF26P5LHISEJ5KR5RKJ435FXJA2DMYN2T5XWNDQPWBI5ITV `
  --a2 GCCJHIUIZHHHMIFDFZZSAGHOFLC2BBTWAH5Q6ZXT72Q5HM3MTS2DTTF7 `
  --a3 GD66LCANUD4H4H73EHDCBKPJQRQV5DWTGUTXRJ6QIKX2DDXQIBUYRQ46
```
Output (verbatim, contract id on the last line):
```
✅ Transaction submitted successfully!
🔗 https://stellar.expert/explorer/testnet/tx/34bf7d5950920a7e9b9b4c6195ab75a283e205dea9482a2a4be52600d2b09f44
✅ Deployed!
CBKMCGJXHXY4PMY2PCKYZ2DNHUL7QZE5GEW3RKMDH272NE475ODBTAGB
```

```powershell
stellar contract deploy --wasm-hash 368da719611f656639bcd9d95c79ea72bbc2cff5681fc28197380995c4c62b78 `
  --network testnet --source-account guard-admin -- `
  --admin GDJE3HMO2GU3SYDC6J2OOUWC22GPJN7JYYUOIIDVTPPWXK7YL3YTW7B5 `
  --registry CBKMCGJXHXY4PMY2PCKYZ2DNHUL7QZE5GEW3RKMDH272NE475ODBTAGB `
  --delay_ledgers 60
```
Output (verbatim):
```
✅ Transaction submitted successfully!
🔗 https://stellar.expert/explorer/testnet/tx/bec69197acbfd8521f5fe113411d934b0c0e3ddf91b995f27281f4afb4ae9a73
✅ Deployed!
CALBINRGMOEVMCULS375X7UUD5MLYG44SPH5CWR7ZX7OVHJEW262QIQW
```

Live reads on the new guarded contract (all verbatim):
```
version()       -> 1
delay_ledgers() -> 60
registry()      -> "CBKMCGJXHXY4PMY2PCKYZ2DNHUL7QZE5GEW3RKMDH272NE475ODBTAGB"
admin()         -> "GDJE3HMO2GU3SYDC6J2OOUWC22GPJN7JYYUOIIDVTPPWXK7YL3YTW7B5"
```

## 3. 2-of-3 attestations for the candidate wasm hash

Both attestations were broadcast with the shipped `guard` CLI (v0.1.0, binary
hash `bde8bbe8efd9c785d829b531510fa606fefbd022764cb92f2674edf0c81249ee`):

```powershell
.\bin\guard.exe attest --baseline contracts/guarded --candidate contracts/candidate `
  --wasm contracts/prebuilt/candidate.wasm `
  --contract-id CALBINRGMOEVMCULS375X7UUD5MLYG44SPH5CWR7ZX7OVHJEW262QIQW `
  --admin-id GDJE3HMO2GU3SYDC6J2OOUWC22GPJN7JYYUOIIDVTPPWXK7YL3YTW7B5 `
  --attester guard-attester1 --registry CBKMCGJXHXY4PMY2PCKYZ2DNHUL7QZE5GEW3RKMDH272NE475ODBTAGB `
  --network testnet --out out/e3-attest-1.json --broadcast
```
Verbatim result: `verdict=pass`, `report_digest 1ae00576…`, wasm hash
`69da5c21…`, broadcast returned `1`, tx
`24bc07855d257e2e3b0b28ae5aa830035e1d10a3a366b0e3db1e787e7860aab0`
(https://stellar.expert/explorer/testnet/tx/24bc07855d257e2e3b0b28ae5aa830035e1d10a3a366b0e3db1e787e7860aab0).

Same command with `--attester guard-attester2 --out out/e3-attest-2.json`:
broadcast returned `2`, tx
`3636e1457fafea3630918dc54d6036554c31a6369c3c91bac13e6ea127aea4a8`
(https://stellar.expert/explorer/testnet/tx/3636e1457fafea3630918dc54d6036554c31a6369c3c91bac13e6ea127aea4a8).

Quorum read (verbatim):
```
PS> stellar contract invoke --id CBKMCGJXHXY4PMY2PCKYZ2DNHUL7QZE5GEW3RKMDH272NE475ODBTAGB `
      --source-account guard-admin --network testnet -- upgrade_allowed `
      --contract_id CALBINRGMOEVMCULS375X7UUD5MLYG44SPH5CWR7ZX7OVHJEW262QIQW `
      --wasm_hash 69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51 `
      --admin_id GDJE3HMO2GU3SYDC6J2OOUWC22GPJN7JYYUOIIDVTPPWXK7YL3YTW7B5 --min_quorum 2
[true,6337305]
```
So `quorum_ledger = 6337305` and `earliest_upgrade_ledger = 6337305 + 60 = 6337365`.
`passing_count` also returned `2`.

## 4. Upgrade refused while the review delay had not elapsed

Attempt at latest ledger `6337309` (closed 2026-12-19T19:56:41Z) — 56 ledgers
before the earliest allowed ledger:

```powershell
stellar contract invoke --id CALBINRGMOEVMCULS375X7UUD5MLYG44SPH5CWR7ZX7OVHJEW262QIQW `
  --source-account guard-admin --network testnet -- `
  upgrade --new_wasm_hash 69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51
```
Verbatim output and exit code:
```
❌ error: transaction simulation failed: HostError: Error(WasmVm, InvalidAction)
Error(WasmVm, InvalidAction): [VM call trapped: UnreachableCodeReached, upgrade]
exit=1
```
No transaction was submitted (simulation failed), so no tx hash exists — same
as the v1 spike's blocked-upgrade behavior.

Why this is the **delay** check and not the quorum check: `upgrade_allowed`
had already returned `[true, 6337305]` on-chain, and the attempt ledger
`6337309 < 6337365`. The guarded contract asserts quorum first, then the
delay; with quorum true, only the delay assertion could fail.

## 5. Upgrade accepted after the review delay elapsed

A watcher polled the latest ledger until it passed `6337366`
(`TARGET_REACHED ledger=6337367 closed_at=2026-12-19T20:01:31Z`). The upgrade
was then re-submitted at latest ledger `6337644` (2026-12-19T20:24:36Z):

Verbatim output and exit code:
```
ℹ️  Simulating transaction…
ℹ️  Signing transaction: 4ab8dd5f308f04f9412b174ed66b54ed4f78d232b503baf9e76f10c3323b13d4
🌎 Sending transaction…
✅ Transaction submitted successfully!
🔗 https://stellar.expert/explorer/testnet/tx/4ab8dd5f308f04f9412b174ed66b54ed4f78d232b503baf9e76f10c3323b13d4
exit=0
```

Post-upgrade live reads (all verbatim):
```
version()       -> 2
delay_ledgers() -> 60          (policy survives the upgrade; candidate keeps the gate)
registry()      -> "CBKMCGJXHXY4PMY2PCKYZ2DNHUL7QZE5GEW3RKMDH272NE475ODBTAGB"
registry.passing_count(...) -> 2
```

## 6. The quorum gate still holds after the delay

With the delay long elapsed, an upgrade to a wasm hash with **no** attestations
(`000…000`) was attempted:

```
❌ error: transaction simulation failed: HostError: Error(WasmVm, InvalidAction)
Error(WasmVm, InvalidAction): [VM call trapped: UnreachableCodeReached, upgrade]
exit=1
```
No transaction submitted. This shows the refusal in step 4 was the delay
window and the quorum requirement is enforced independently.

## 7. What this proves / does not prove

- **Proven (live, on testnet):** a new deployment with a practical
  (`60`-ledger ≈5-minute) review window blocks `upgrade()` between quorum and
  `quorum_ledger + delay`, accepts it after, keeps the 2-of-3 quorum gate
  active afterwards, and preserves the policy across the upgrade.
- **Not claimed:** a mainnet deployment; the production preset
  (`deployments/presets/production.json`) is configuration only.
- **Not claimed:** any change to the submitted spike — the v1 contracts,
  `deployments/testnet.json` and `docs/evidence/testnet.md` records are
  unchanged; this proof uses new contract instances and a new record
  (`deployments/testnet-delay-proof.json`).

## 8. Reproduce it yourself

1. `stellar contract invoke --id CALBINRGMOEVMCULS375X7UUD5MLYG44SPH5CWR7ZX7OVHJEW262QIQW --source-account <identity> --network testnet -- version` → `2`.
2. `stellar contract invoke --id CALBINRGMOEVMCULS375X7UUD5MLYG44SPH5CWR7ZX7OVHJEW262QIQW --source-account <identity> --network testnet -- delay_ledgers` → `60`.
3. Open https://stellar.expert/explorer/testnet/tx/4ab8dd5f308f04f9412b174ed66b54ed4f78d232b503baf9e76f10c3323b13d4 — the accepted upgrade.
4. Open the two attestation txs in section 3 and check they call `attest` on registry `CBKMCGJXHXY4PMY2PCKYZ2DNHUL7QZE5GEW3RKMDH272NE475ODBTAGB`.
5. Re-attempt the step-4 style upgrade against the old blocked state is no longer possible (delay elapsed); the zero-hash attempt in section 6 reproduces the quorum refusal at any time.

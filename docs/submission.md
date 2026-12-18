# Proofgate — DoraHacks Stellar Hacks: Full Orbit Submission

**SUBMITTED on 2026-12-18.** DoraHacks confirmed that Proofgate was submitted to
Stellar Hacks: Full Orbit and is **under review**. Build:
https://dorahacks.io/build/55387

The text below records the submitted project content and supporting evidence. The optional narrated
video remains unrecorded; the linked MP4/GIF is a real-output clip rendered from the actual terminal log.

---

## Repository

**URL:** https://github.com/Soro-merge/proofgate
**Tag:** [`v1.0.0-hackathon`](https://github.com/Soro-merge/proofgate/releases/tag/v1.0.0-hackathon)
**Network:** Stellar testnet
**License:** MIT (in repo)

---

## Problem (150 words)

Every Soroban team upgrades contracts with `admin.require_auth()` or a multisig+timelock. That still lets signers approve an **unverified** build — nothing independent checks the artifact. Proofgate puts the check on-chain: a registry that only counts attestations from an immutable allowlist (never the contract's own admin), a guarded contract that refuses `update_current_contract` until a 2-of-3 quorum exists AND a review delay has elapsed, and a CLI that anyone can run to recompute the scan and prove the receipt instead of trusting it.

---

## Solution (150 words)

Proofgate is three things:
1. **Registry contract** — 3 immutable attesters, self-attestation rejected, quorum = 2-of-3 distinct attesters, records the exact ledger the quorum formed.
2. **Guarded contract** — `upgrade()` calls registry `upgrade_allowed()`, enforces review delay (quorum ledger + N ledgers), only then calls `update_current_contract`.
3. **`guard` CLI** — scans baseline-vs-candidate source for 6 upgrade hazards, emits deterministic digest, builds attestation receipt, and `verify` recomputes everything from source+wasm so anyone can prove the on-chain claim.

The demo shows: vulnerable contract → 6 findings (blocked upgrade); remediated contract → 0 findings (allowed after quorum+delay); tampered receipt → MISMATCH; self-attestation/outsider → rejected. All on testnet with real tx hashes.

---

## How to Run

```bash
# Offline replay (no toolchain needed if bin/guard.exe exists)
bash scripts/demo.sh

# Live (publishes a real attestation)
bash scripts/demo.sh --live
```

Windows: `powershell -ExecutionPolicy Bypass -File scripts\demo.ps1 [-Live]`

---

## Contract IDs & Transaction Hashes (Testnet)

| Contract | ID |
| --- | --- |
| Registry | `CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX` |
| Guarded v1→v2 | `CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F` |
| Candidate v2 wasm | `69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51` |

| Event | Tx Hash | Explorer |
| --- | --- | --- |
| Registry deploy | `978232c4903457d5555321e86867bf6ce6ff9d815e21e2b12138e26f0e8b112a` | [link](https://stellar.expert/explorer/testnet/tx/978232c4903457d5555321e86867bf6ce6ff9d815e21e2b12138e26f0e8b112a) |
| Guarded deploy | `c86bf8c3cbdeb210be0f38a35654dc58919e85cb29e935b7881d6dadc314466a` | [link](https://stellar.expert/explorer/testnet/tx/c86bf8c3cbdeb210be0f38a35654dc58919e85cb29e935b7881d6dadc314466a) |
| Candidate upload | `404dfa341b616c30551d54b13a22a9b42887917045d8a861fe91282279d7e083` | [link](https://stellar.expert/explorer/testnet/tx/404dfa341b616c30551d54b13a22a9b42887917045d8a861fe91282279d7e083) |
| Attestation 1 | `4bf9df74b046522e6ca12843da1503ee53c7167617f7fa27ff5b2882abccacb2` | [link](https://stellar.expert/explorer/testnet/tx/4bf9df74b046522e6ca12843da1503ee53c7167617f7fa27ff5b2882abccacb2) |
| Attestation 2 | `2c9b6d2e241a94fe8cc7c148d1c9078b12f5715125eed94f03f6a5fc8e0f654f` | [link](https://stellar.expert/explorer/testnet/tx/2c9b6d2e241a94fe8cc7c148d1c9078b12f5715125eed94f03f6a5fc8e0f654f) |
| Attestation 3 (CLI) | `1a0133b1d3b10f5a2c37560298b9785e6ae5fae9ac9b02e9bb18e1c28e6d0d6e` | [link](https://stellar.expert/explorer/testnet/tx/1a0133b1d3b10f5a2c37560298b9785e6ae5fae9ac9b02e9bb18e1c28e6d0d6e) |
| Successful upgrade | `cf4de2506acaf86ad4a3416dcb6e65bfd9f30e6b94b3218b50c85abca5d75978` | [link](https://stellar.expert/explorer/testnet/tx/cf4de2506acaf86ad4a3416dcb6e65bfd9f30e6b94b3218b50c85abca5d75978) |

**Blocked/forged paths (no tx by design):**
- Unattested upgrade → simulation error `UnreachableCodeReached` (run `bash scripts/reproduce-blocked-upgrade.sh`)
- Self-attestation (admin) → rejected
- Non-allowlisted attester → rejected

---

## Supporting Links

- Repository: https://github.com/Soro-merge/proofgate
- Documentation: https://github.com/Soro-merge/proofgate/tree/main/docs
- CONTRIBUTING: https://github.com/Soro-merge/proofgate/blob/main/CONTRIBUTING.md
- Demo clip rendered from the real clean-clone terminal log:
  [`docs/media/proofgate-demo.mp4`](https://github.com/Soro-merge/proofgate/blob/main/docs/media/proofgate-demo.mp4)
  (and `proofgate-demo.gif`); this is a real-output clip, not a narrated screen recording.
- Live demo video: NOT YET RECORDED
- Feature guide: https://github.com/Soro-merge/proofgate/blob/main/docs/FEATURE-GUIDE.md
- Guided tour: https://github.com/Soro-merge/proofgate/blob/main/docs/tour/onboarding.md

---

## Reused vs New Work

- **Reused:** Soroban SDK 29, standard crates (clap, serde, sha2, anyhow, hex), architecture inspired by earlier static-analysis work (`soroban-mergeguard`).
- **New (in-window):** Registry contract, Guarded contract, Candidate v2, `guard` CLI (scan/attest/verify), fixtures, demo scripts, GitHub Action, report page, docs, CI/release workflows.
- **Initial product commit:** `7b23de9`. No pre-existing product repository was imported, so there is
  no `foundation-baseline` tag. All product code was written inside the hackathon window.

---

## Limitations (Honest)

- Review delay is 1 ledger in spike; production would use a real window (e.g., 17280 ledgers ≈ 24h)
- Registry allowlist immutable at construction; rotation is future work
- Scanner is source-level; no storage-layout recovery from wasm
- Live chain steps need Stellar CLI; offline REPLAY is default and labelled
- Linux/macOS prebuilt binaries via CI release job (not local)
- No hosted service, no ZK, no web dashboard

---

## Demo Video Script (90 seconds)

1. **0-5s** — Title card: "Proofgate: Soroban upgrades that can't ship without proof"
2. **5-15s** — `bash scripts/demo.sh` starts; vulnerable pair scanned → 6 findings (rule id, file:line)
3. **15-25s** — Remediated pair scanned → 0 findings, `verdict=pass`
4. **25-40s** — Attestation receipt built (offline); `guard verify` → all MATCH
5. **40-50s** — Tampered receipt → MISMATCH report_digest
4. **50-60s** — On-chain: guarded contract version is 2; registry passing_count=3
5. **60-70s** — Blocked upgrade reproduction → refused in simulation
6. **70-80s** — Explorer links: registry, guarded, 3 attestations, allowed upgrade
7. **80-90s** — Final frame: GitHub repo, "Soroban upgrades that can't ship without proof"

---

## Eligibility Confirmation

- [x] Public repo with full source: https://github.com/Soro-merge/proofgate
- [x] Runs on Stellar testnet with contract IDs: registry `CBEQFVNL5...`, guarded `CDUQ4WEW...`
- [x] Transaction hashes provided for all on-chain events
- [x] README "How to run" with one command: `bash scripts/demo.sh`
- [ ] Optional narrated demo video recorded (90 sec); real-output MP4/GIF is linked above
- [x] Tag `v1.0.0-hackathon` pushed and release published: https://github.com/Soro-merge/proofgate/releases/tag/v1.0.0-hackathon
- [x] Submitted on 2026-12-18 and under review: https://dorahacks.io/build/55387

---

## Submission Time

Target: **2026-12-28 12:00 UTC** (32-hour buffer before hard deadline 2026-12-29 20:00 UTC)

---

## Contact

Builder: Independent builder (DoraHacks account `eleven-smg`)
Email: [via DoraHacks account]
Telegram: [provided privately to the organizers through DoraHacks]
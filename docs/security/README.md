# Security documentation index

Status date: **2026-12-29**. No third-party security audit has been performed.

| Document | What it covers | Status |
| --- | --- | --- |
| [audit-readiness.md](audit-readiness.md) | External audit readiness pack (G12): scope/assets, known findings and unfixed items, evidence index, auditor checklist, budget/funding placeholders, SCF application draft template, internal self-review checklist | Preparation only — **not an audit report** |
| [../threat-model.md](../threat-model.md) | Threat model, G5 contract gaps, proposed attester runbook, out-of-scope list | Living document; gaps unfixed in shipped code |
| [../research/registry-storage-growth.md](../research/registry-storage-growth.md) | Storage growth, write amplification and rent caveats for the registry receipt map (G12 characterization) | Research note; rent limits not verified on-chain |
| [../research/wasm-storage-layout.md](../research/wasm-storage-layout.md) | Why compiled wasm cannot recover storage layout | Research note |
| [../design/v5-registry-hardening.md](../design/v5-registry-hardening.md) | Planned hardening (`registry-hardened`, `guarded-v2`, per-key persistent storage) | **PLANNED — not built** |
| [../design/v4-ast-analysis.md](../design/v4-ast-analysis.md) | Scanner AST design and the shipped subset | Design note |
| [../design/attester-rotation-timelock.md](../design/attester-rotation-timelock.md) | Timelocked attester rotation design (shipped frozen in `registry-timelock`) | Design note |
| [../field-reports/real-scans-v5.md](../field-reports/real-scans-v5.md) | Current corpus field report and scanner blind spots (§8) | Current |
| [../field-reports/real-scans-v4.md](../field-reports/real-scans-v4.md) · [real-scans-v3.md](../field-reports/real-scans-v3.md) | Earlier corpus reports (frozen) | Historical |
| [../verification/v3-project-policy.md](../verification/v3-project-policy.md) | v3 release verification, CI run IDs, digests | Recorded evidence |
| [../evidence/testnet.md](../evidence/testnet.md) | Testnet deployment record and read commands | Frozen v1/v2 testnet |

Roadmap and status: [ROADMAP.md](../../ROADMAP.md) (G12 PARTIAL — external audit
BLOCKED; no audit has been booked, quoted or funded).
Pilot onboarding kit: [../traction/pilot-onboarding.md](../traction/pilot-onboarding.md).

# Verification documents — index

Status as of 2026-12-29 (`guard 3.0.0`, `v3.0.0`; unreleased scanner refinements
on `main` are recorded in the v5 field report). Frozen historical records are
kept unchanged; current release evidence lives in the v3 documents.

| Document | Scope | Status |
| --- | --- | --- |
| [`v3-project-policy.md`](v3-project-policy.md) | **Current.** Scanner v3, policy reporting (SARIF, Markdown summary, `policy init`, `$schema`), JSON Schemas, action/workflows, dashboard v3, docs, release `v3.0.0`; local runs + GitHub run IDs in §10 | Current (2026-12-24) |
| [`v2-policy-gate.md`](v2-policy-gate.md) | Policy-as-code gate v2.0.0 (8-rule catalogue, v2 digests, CI/release runs) | Frozen v2 record |
| [`ci-and-release.md`](ci-and-release.md) | CI, release and download checks for `v1.0.0-hackathon` | Historical v1 snapshot |
| [`clean-clone-windows.md`](clean-clone-windows.md) | Clean-clone Windows build/run for v1 | Historical v1 snapshot |
| [`sabotage-windows.md`](sabotage-windows.md) | v1 sabotage/negative checks | Historical v1 snapshot |
| [`e1-e2-hardening.md`](e1-e2-hardening.md) | v1 hardening items E1–E2 | Historical v1 snapshot |
| [`e3-testnet-delay-proof.md`](e3-testnet-delay-proof.md) | Testnet review-delay proof (E3) | Historical v1 snapshot (on-chain record unchanged) |
| [`e4-attester-rotation-proof.md`](e4-attester-rotation-proof.md) | Attester-rotation testnet proof (E4) | Historical v1 snapshot (on-chain record unchanged) |
| [`e6-dashboard.md`](e6-dashboard.md) | v1 offline dashboard (E6) | Historical v1 snapshot |
| [`dorahacks-submission.md`](dorahacks-submission.md) | DoraHacks Build 55387 submission record + v3 addendum note | Submission record (2026-12-18) + 2026-12-25 addendum note |

Related evidence outside this folder:

- [`../FEATURE-GUIDE.md`](../FEATURE-GUIDE.md) — full shipped feature inventory (v3).
- [`../tour/onboarding.md`](../tour/onboarding.md) — step-by-step CLI/API tour (v3).
- [`../tour/dashboard-onboarding.html`](../tour/dashboard-onboarding.html) — self-contained dashboard tour.
- [`../field-reports/real-scans.md`](../field-reports/real-scans.md) — historical `guard 0.1.0` field report.
- [`../field-reports/real-scans-v3.md`](../field-reports/real-scans-v3.md) — `guard 3.0.0` real-world corpus report (frozen baseline).
- [`../field-reports/real-scans-v4.md`](../field-reports/real-scans-v4.md) — `guard 3.0.0` corpus rerun after the P5 scanner-precision wave (95 findings, 21 TP / 74 FP; frozen).
- [`../field-reports/real-scans-v5.md`](../field-reports/real-scans-v5.md) — `guard 3.0.0` corpus rerun after the G13 next wave (26 findings, 26 TP / 0 FP).
- [`../positioning.md`](../positioning.md) — problem, competitive positioning, distribution and funding options.
- [`../threat-model.md`](../threat-model.md) — assets, actors, trust assumptions and attester operations.
- [`../submission.md`](../submission.md) — 2026-12-18 submission text + dated v3.0.0 addendum for the DoraHacks listing.

## Frozen artifacts (not changed by v2/v3)

- `v1.0.0-hackathon` tag and release; v1 spike contracts and `contracts/prebuilt/*`.
- `deployments/testnet.json`, `docs/evidence/testnet.md`.
- Recorded demo media `docs/media/proofgate-demo.mp4`, `proofgate-demo.gif`,
  `proofgate-demo-narrated.mp4`, `docs/media/frames/*`, and the narration script.
- Historical field reports (`docs/field-reports/real-scans.md`).
- `docs/verification/v2-policy-gate.md` (v2 record).

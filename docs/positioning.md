# Proofgate -- Positioning, Distribution and Business Model

Status: **design and positioning document, dated 2026-12-25.** It describes a
problem, where the shipped product fits, and options that are **not built or
funded**. Nothing here is a claim of users, pilots, revenue, funding, audits or
partnerships. See the honest status at the end and
[docs/FEATURE-GUIDE.md](FEATURE-GUIDE.md) section 15 for what does not exist.

## 1. The opportunity

A Soroban contract can be upgraded in place with `update_current_contract`: the
contract ID and its stored data stay, and the code behind them changes. That
makes every upgrade a high-impact transaction -- a bad build can silently drop
an authorisation check, change an entry point that existing clients call, or
reorder a `DataKey` enum so that stored data no longer decodes. The common
controls today are `admin.require_auth()` or a multisig plus a timelock (the
pattern in the official SDF upgradeable example and OpenZeppelin's upgradeable
examples, both scanned in
[docs/field-reports/real-scans.md](field-reports/real-scans.md)). Those
controls answer **who** may approve an upgrade and **when** it may land. They
do not independently check **what artifact is being shipped**: signers can
approve a build nobody diffed, and the chain accepts it. Proofgate is an
attempt to put that check on-chain and in CI: a diff-based hazard scan of the
source, a public-interface wasm diff, a reviewed policy file, a recomputable
receipt, and a guarded `upgrade()` that only runs after a 2-of-3 attester
quorum and an enforced review delay. No adoption or market-size statistics are
claimed here; none were measured.

## 2. Where Proofgate fits

**Proofgate complements security audits; it does not replace them.** It is a
narrow, repeatable pre-upgrade hazard gate and an attestation mechanism, not a
general security review. The shipped scanner has 10 source-level rules and is
a heuristic parser (see the limits in
[docs/FEATURE-GUIDE.md](FEATURE-GUIDE.md) section 3 and section 15); the wasm
tool compares public interfaces only and cannot recover storage layouts
([docs/research/wasm-storage-layout.md](research/wasm-storage-layout.md)).

| Category | What it does (generically) | Where it fits in the workflow | How Proofgate differs | What Proofgate does NOT do |
| --- | --- | --- | --- | --- |
| Manual security audits | Human experts review design, business logic, access control and code for a point in time. | Before mainnet launch and before major protocol changes; periodic re-review. | Proofgate runs on every upgrade candidate in CI, produces deterministic outputs (`report_digest`, `policy_digest`), and can enforce quorum + delay on-chain. It is automated and repeatable, not judgment. | It is not an audit, not a substitute for one, and does not review business logic, economic design or deployed-contract history. |
| Multisig + timelock upgrade stacks | Control which keys must sign an upgrade and how long after approval it may execute. | On-chain governance / operations layer for admin actions. | Proofgate wraps `update_current_contract` and requires a 2-of-3 quorum of allowlisted attesters (never the contract admin) over the exact new wasm hash, then a review delay measured from the ledger where quorum formed. Existing multisig/timelock stacks remain useful; Proofgate can sit beside them as the artifact check. | It does not replace multisig key management or timelocks for other admin functions; its quorum has no economic stake, slashing or fraud proof (see [docs/threat-model.md](threat-model.md)). |
| Soroban source linters / static analyzers (for example CoinFabrik Scout) | Publicly known category: source-level linting/static analysis that flags suspicious Soroban contract code. Capabilities change over time; **verify current capabilities from the vendor's own docs before citing or comparing**. | Editor / CI, per commit, for general vulnerability awareness. | Proofgate compares a baseline tree to a candidate tree (auth removed/added, `DataKey` and enum drift, entry point changes), adds a policy-as-code gate with SARIF + Markdown output, a wasm public-interface diff, and on-chain quorum attestation. No feature-by-feature comparison with any named tool is claimed here. | Proofgate is not a general vulnerability linter, has only 10 upgrade-hazard rules, and does not find reentrancy, arithmetic, oracle or logic bugs. |
| Generic SAST / CI tools | Language-agnostic pattern, dependency and code-quality checks across a repository; findings in CI. | Every push / PR in the pipeline. | Proofgate is Soroban-upgrade-specific and emits SARIF 2.1.0 and a GFM step summary meant to sit next to these tools; it can fail a PR on a policy threshold and feed the same digest into an on-chain receipt. | It is not a general SAST engine, has no CVE or dependency database, and the composite action does not upload SARIF to GitHub code scanning itself (the caller wires `upload-sarif`). |
| **Proofgate** | Baseline-to-candidate upgrade hazard scan + public wasm interface diff + reviewed policy file + recomputable receipt + on-chain attester quorum and review delay. | PR / CI gate before an upgrade (action, CLI, policy SARIF/summary), then attester receipts and the guarded `upgrade()` on-chain. | Diff rules, policy-as-code, wasm interface diff, and on-chain enforcement of attestation and delay on the exact wasm hash. | Not a full audit, not formal verification, not a fuzzer, not runtime monitoring, not a hosted write service, no ZK proofs, no mainnet deployment. |

What ships today (verified in [docs/FEATURE-GUIDE.md](FEATURE-GUIDE.md) and
[docs/verification/v3-project-policy.md](verification/v3-project-policy.md)):
`guard` 3.0.0 (10 scan rules; `policy check` with text/json/sarif/markdown
output; `attest`, `verify`, `wasm inspect`, `wasm diff`; strict JSON Schemas),
the composite action v3, the v1 immutable registry and v2 timelocked-rotation
registry plus the guarded contract, and a read-only static dashboard.

## 3. Distribution

What already exists in this repository (no external distribution yet):

- **Composite GitHub Action** at
  [.github/actions/proofgate/action.yml](../.github/actions/proofgate/action.yml):
  a repo-local composite action callable as
  `uses: Soro-merge/proofgate/.github/actions/proofgate@<ref>`. It downloads a
  checksummed Linux `guard` binary (or uses a provided one), runs scan +
  policy gate, writes `report.sarif`, `policy-report.sarif` and
  `policy-summary.md`, appends the summary to `$GITHUB_STEP_SUMMARY`, uploads
  artifacts (30-day retention), and fails the job on a failing verdict. Limits:
  bash + `jq`, GitHub-hosted Ubuntu only; the attestation step is offline-only
  and never broadcasts; SARIF is not auto-uploaded.
- **Release binaries**: 12 assets per tag (`v3.0.0`), four OS binaries with
  `.sha256` files, prebuilt wasms and `SHA256SUMS.txt`
  ([docs/FEATURE-GUIDE.md](FEATURE-GUIDE.md) section 10).
- **Read-only dashboard** at <https://soro-merge.github.io/proofgate/>: static
  showcase of 13 real bundles generated by
  [scripts/build-site.py](../scripts/build-site.py); no backend, no wallet, no
  writes. It is a demonstration surface, not a product users log in to.
- **Docs and tours**: [README](../README.md),
  [Feature guide](FEATURE-GUIDE.md), [guided tour](tour/onboarding.md),
  [dashboard tour](tour/dashboard-onboarding.html), one-command offline demo,
  and published JSON Schemas under `/schemas/`.

**PLANNED (not started, no dates promised):**

- [ ] Publish a Marketplace-ready wrapper action in a separate repo (GitHub
  Marketplace requires a JavaScript or Docker action; a composite action
  cannot be listed). It would wrap the same `guard` binary and outputs. This
  is the main reason the current Action has no Marketplace listing.
- [ ] A hosted PR-commenting CI tier (design sketch only; section 4).
- [ ] Recruit and publish the first independent attester set under the runbook
  in [docs/threat-model.md](threat-model.md) section 4, with a public testnet
  deployment and disclosed identities.
- [ ] A written case study from a real team -- only if one consents; none
  exists today, and none will be invented.
- [ ] Mainnet-readiness checklist and an external review of the contracts and
  CLI by a qualified third party (not booked, not funded).

### 30-day / next-wave plan (all PLANNED, none done)

| # | Item | Verification if done | Status |
| --- | --- | --- | --- |
| 1 | Publish threat model + positioning (this file and [threat-model.md](threat-model.md)). | Files exist and every link resolves. | PLANNED (being written now) |
| 2 | Recruit 3 named independent attesters and run one public testnet upgrade end-to-end. | Testnet tx hashes + published attester identities. | PLANNED |
| 3 | Ship a JS/Docker wrapper action repo with Marketplace metadata. | Marketplace listing live + a passing run from a repo outside `Soro-merge`. | PLANNED |
| 4 | Fix the top threat-model gaps: re-proposal griefing, receipt-slot consumption, minimum delay in the guarded constructor. | Unit tests + testnet proof for each change. | PLANNED |
| 5 | Design partners for a hosted CI beta: 3-5 external teams giving written feedback. | Signed (or emailed) feedback notes, no revenue assumed. | PLANNED |
| 6 | Apply to an ecosystem grant for attester stipends and audit review. | Submitted application; outcome recorded honestly either way. | PLANNED |

## 4. Business / funding model options (design options only)

No option below has been priced, validated, sold or funded. They are listed
with who would pay, why they might, and the risks.

### Option A -- Free MIT OSS core

Who pays: nobody; it already ships under [MIT](../LICENSE). Why: adoption and
goodwill; the CLI, contracts, action and schemas stay free. Risks: no revenue
to sustain maintenance or audits; free tools can be forked or ignored; the
security-sensitive parts (attester operations, incident response) need funding
that a free core does not generate.

### Option B -- Hosted PR-commenting CI service tier (design sketch)

Flow: a GitHub App webhook on `pull_request` receives the repo + commit ->
fetches baseline and candidate trees (and optional wasm artifacts) -> runs
`guard scan` / `guard policy check` -> posts a PR check + sticky comment with
verdict, top findings and the Markdown summary -> uploads SARIF to the repo's
code scanning -> stores the signed digest for audit history. Who pays: teams
that want a zero-setup gate and a central waiver/audit trail without wiring
workflows. Why they might: no YAML to maintain, policy + waivers recorded in
one place, PR comments visible to reviewers. Pricing idea only: a flat
per-active-repository monthly fee with public repos free; no price is set or
tested. Risks: Proofgate would receive private source code (confidentiality,
data retention, regional/privacy obligations); server and CI compute costs;
GitHub App review and installation friction; teams can already run the free
composite action in GitHub Actions, so willingness to pay is unproven.

### Option C -- SCF / ecosystem public-goods grant

Source: Stellar Community Fund or a similar ecosystem program (rules and
eligibility vary by round -- verify current guidelines before relying on
them). Who pays: the ecosystem treasury. Why: open-source upgrade safety is a
public good for Soroban, and grant money can fund attester stipends and a
contracted external review that no single team would pay for. Risks: not
applied for, no award exists, grant cycles are uncertain, milestone reporting
is real work, and grant dependence is not a business model. Any funds would
be disclosed.

### Option D -- Paid audit-readiness reports

What: a packaged report (scan + wasm diff + policy evaluation + receipts +
written manual review notes) prepared by or with qualified security reviewers
to hand to an auditor. Who pays: teams preparing for a launch or a paid audit.
Why they might: shorter audit time and a documented upgrade history. Risks:
requires credible security expertise (not yet secured), liability for missed
issues, and a real risk of being read as "an audit" -- it must be labelled
audit-preparation, never an audit, and the [README](../README.md) promise that
Proofgate is not an audit stays.

### Option E -- Attestation-as-a-service (teams pay attesters)

What: a pool of vetted, independent attesters performs the off-chain review
(re-run `guard verify`, inspect the diff) and signs the on-chain receipts;
contract teams pay per attestation or a retainer. Who pays: contract teams
wanting access to qualified, independent reviewers. Why they might: 2-of-3
attestation is required before a guarded upgrade, and a small team may not
know three trusted independent parties. **The core risk is the conflict of
interest: if the team seeking approval pays the attesters, the attester is
economically dependent on the party being gated.** Mitigations to design in
before any such service exists: no outcome-contingent pay (never pay only on a
pass), a published fee schedule, ecosystem/SCF-funded stipends so attesters
are not dependent on one deployer, disclosed conflicts with mandatory
recusal, and rotation as a standing recourse. Other risks: liability for a
missed flaw, unclear legal/regulatory treatment of paid attestations, and
reputational damage from any pay-for-approval perception. A foundation-paid
model (Option C funds attesters, teams pay nothing) is the lower-conflict
variant and should be tried first.

## 5. Why now

Soroban is young and upgradeable contracts are already a common pattern:
Stellar's own example suite and OpenZeppelin's Stellar contracts both ship
upgradeable examples, and the shared upgrade mechanism (`update_current_contract`
behind an admin check) has no built-in verification step. As more value lives
in Soroban contracts, an upgrade becomes the single highest-impact transaction
a deployed protocol can make: one leaked admin key is bad, but one
un-inspected approved build can break every caller and every stored record at
once. Tooling norms for Soroban are still forming, so an open, MIT,
testnet-proven primitive (quorum + review delay + recomputable receipt) can be
adopted, forked or standardised before it is captured by a single vendor. We
deliberately cite no growth statistics here: we have not measured them.

## 6. Honest status (2026-12-25)

- **External users: zero known.** The last recorded measurement
  ([docs/verification/v3-project-policy.md](verification/v3-project-policy.md)
  section 11, E7) shows 0 stars, forks, watchers, external contributors,
  issues, PRs or mentions; owner/CI traffic is not adoption.
- **Funding: none.** No grant, no revenue, no paid tier, no investors, no
  sponsor. Everything in sections 3 and 4 marked PLANNED is not done.
- **Network: testnet only.** No mainnet deployment; the production preset
  ([deployments/presets/production.json](../deployments/presets/production.json))
  is configuration only.
- **Audits: none.** No external audit of the contracts, CLI, action or site
  has been performed. The DoraHacks Build 55387 was under review as of
  2026-12-25 ([docs/verification/dorahacks-submission.md](verification/dorahacks-submission.md));
  that is a submission, not adoption or a result.
- **Partnerships: none.** No named tool, auditor or company endorses or
  partners with Proofgate. CoinFabrik Scout is named above only as a publicly
  known category example and has not reviewed or endorsed this document.

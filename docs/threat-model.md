# Proofgate -- Threat Model and Attester Runbook

Status: **analysis and proposal, dated 2026-12-25.** This covers the code as shipped
(`guard` 3.0.0; contracts unchanged since v2). It is **not** the result of an external
audit -- none has been performed. The attester selection, compensation and operations
section is a **PROPOSED runbook**: no external attesters exist, no compensation model is
agreed, and nothing in it is implemented in code. Line numbers refer to this repository.
Likelihood and impact ratings are qualitative judgement, not measurements.

## 1. Assets

| Asset | Where it lives | Why it matters |
| --- | --- | --- |
| Upgrade authority | `Admin` address stored in the guarded contract (`contracts/guarded/src/lib.rs`); `upgrade()`. | The only key that can call `upgrade()`, and only to an attested hash after the delay. |
| Registry receipt map | `DataKey::Receipts`, a `Map<(contract_id, wasm_hash), Vec<Receipt>>` in registry **instance** storage (v1 lines 52-55, v2 lines 93-96). | The evidence that a quorum exists. Losing or bloating it breaks the gate. |
| Attester keys | Three Stellar accounts pinned at registry construction (`Attester1..3`). | Any two can form a quorum for any artifact (section 3). |
| Admin authority | Guarded `Admin` (instance storage); the registry constructor's `admin` argument. | Can refuse to upgrade; picks the registry, attesters and delay at deployment. |
| Review delay | Guarded `DelayLedgers` (instance storage); registry-timelock `RotationDelay`. | The only reaction window before an upgrade or rotation lands. |
| Policy files | The team's `proofgate.json` (`proofgate-policy/1`) and CI workflow in the adopter's repo. | Decide what fails a PR and which findings are waived. Not on-chain. |
| CI trust | Composite action, release binaries, checksums, runner. | Whoever controls the tool or workflow controls the reported verdict. |

## 2. Actors

- **Contract admin / deployer** -- holds the guarded `Admin` key; chooses the registry,
  attesters and delay at deployment. **Three attesters** -- allowlisted keys; 2 of 3 are
  needed for a quorum and a rotation. **Release manager** -- runs `guard scan` /
  `policy check` / `attest`, opens the upgrade PR.
- **Attackers** -- external outsider; one compromised attester; two colluding attesters;
  a malicious or compromised admin; supply-chain attacker in CI, dependencies or releases.

## 3. What the code actually enforces, and what is trusted

### Guarded contract (`contracts/guarded/src/lib.rs`)

- Constructor (lines 30-37) stores `Admin`, `Registry`, `DelayLedgers` and `MinQuorum = 2` in instance
  storage; there are no setters. It does **not** reject `delay_ledgers = 0` or `1`. The production value
  (`17280` ledgers, about 24h) is a deployment preset only
  ([deployments/presets/production.json](../deployments/presets/production.json)); the submitted v1 spike
  used delay `1`.
- `upgrade(new_wasm_hash)` (lines 64-103) reads the stored values, calls `admin.require_auth()` (line 74),
  invokes `registry.upgrade_allowed(own_address, new_wasm_hash, admin, min_quorum)` (lines 76-89), asserts
  `allowed` (lines 90-93), asserts `ledger.sequence() >= quorum_ledger + delay` (lines 94-100), and only
  then calls `update_current_contract` (lines 101-102).
- Enforced: no upgrade without admin auth; none for a hash lacking a passing quorum; none before the delay
  measured from the quorum-forming attestation's ledger. The guarded contract always supplies its stored
  `admin` as `admin_id`. Trusted: the deployer picked independent attesters and a sane delay, and the
  attested wasm was built from the reviewed source (see gap 6).

### Registry v1 (`contracts/registry/src/lib.rs`)

- `MAX_ATTESTERS = 3` (line 35); three distinct attesters, none equal to the constructor
  `admin`, are pinned at construction (lines 39-56). No setter and no rotation.
- `attest` (lines 80-116): caller must be allowlisted (lines 89-92); asserts
  `attester != admin_id` (line 93); `require_auth()` (line 94); caps the per-key list at
  3 receipts (line 99); rejects a duplicate from the same attester (lines 100-105);
  appends `{attester, pass, tool_version, ledger}` (lines 106-111).
- `passing_count` (lines 119-139) and `upgrade_allowed` (lines 145-177) count receipts
  with `pass` true and `attester != admin_id`; `upgrade_allowed` accepts `min_quorum`
  1..=3 (line 152) and returns the ledger of the `min_quorum`-th earliest passing receipt.
  There is no delete or overwrite.

### Registry v2 with rotation (`contracts/registry-timelock/src/lib.rs`)

Same gate behaviour and limits as v1, plus `MIN_ROTATION_APPROVALS = 2` (line 62); a constructor requiring
`rotation_delay_ledgers >= 1` (line 85); `propose_rotation` (lines 150-178, one allowlisted signer, replaces
any pending request); `approve_rotation` (lines 182-204, adds a second distinct allowlisted signer); and
`apply_rotation` (lines 209-257), which re-checks the pending request, counts distinct **currently allowlisted**
approvals >= 2 (lines 221-230), checks the delay (lines 232-243), re-validates the new set, overwrites
`Attester1..3` and clears the request. After rotation, removed attesters' receipts stop counting (lines 317,
346) though they stay in the list and `receipt_count` still includes them; receipts are never deleted.
`pending_rotation()` is readable on-chain while a rotation is pending.

### Gaps visible in the code (all proposed fixes are roadmap items in section 5)

1. **`admin_id` is caller-supplied.** `attest` (v1 line 87, v2 line 270) and all three rotation calls take
   `admin_id` as an argument; neither registry reads its stored `DataKey::Admin` (set at v1 line 48 / v2
   line 86). Through the guarded `upgrade()` path this is safe because the guarded contract passes its own
   stored admin, so an admin's receipt never counts there. Off-chain readers must pass the real admin
   themselves, and the rotation rule "new attester != admin" is only as good as the `admin_id` the approving
   attesters sign with. Test `lying_admin_id_can_only_fail_apply_never_seat_the_admin`
   ([contracts/registry-timelock/src/test.rs](../contracts/registry-timelock/src/test.rs) lines 323-337)
   covers a mismatched caller, not a quorum that consistently lies -- but such a quorum already holds
   rotation authority (next point).
2. **Rotation authority equals quorum authority (2-of-3).** Two compromised or colluding attesters can pass
   any artifact and rotate the third out. The rotation timelock only makes this visible; there is no veto
   ([docs/FEATURE-GUIDE.md](FEATURE-GUIDE.md) section 15;
   [docs/design/attester-rotation-timelock.md](design/attester-rotation-timelock.md) T3;
   [docs/verification/e4-attester-rotation-proof.md](verification/e4-attester-rotation-proof.md) section 7).
3. **Re-proposal griefing.** A new proposal replaces the pending one and resets approvals (v2 lines 167-176;
   test `re_proposal_resets_approvals`). One leaked key still on the allowlist can keep replacing an honest
   rotation proposal during the delay and prevent its removal.
4. **No minimum delay on the guarded side.** `delay_ledgers` is trusted from deployment; nothing stops `0`
   or `1`. The registry rotation delay does enforce `>= 1`.
5. **Receipt slots are consumed even by failed attestations.** `attest` checks `list.len() < MAX_ATTESTERS`
   before recording, regardless of `pass` (v1 line 99, v2 line 282). A `pass=false` receipt uses one of the 3
   slots and cannot be replaced by the same attester; after two failed receipts the pair can never reach 2
   passing receipts. After a rotation a full list blocks the new attester too (testnet:
   [docs/verification/e4-attester-rotation-proof.md](verification/e4-attester-rotation-proof.md) lines
   97-102, "attestation list full"). Only a new wasm hash (a rebuild) resets it.
6. **No on-chain link between receipt JSON and source, and no receipt contents getter.** The on-chain
   `Receipt` stores only attester, pass, `tool_version` and ledger (v1 lines 23-30); `report_digest`,
   `tool_binary_hash` and `verdict` live only in the off-chain receipt JSON checked by `guard verify`. Neither
   registry returns receipt contents or the attesters behind a past quorum, and neither emits events -- only
   aggregate counts, `upgrade_allowed`, and (v2) `attesters()` and `pending_rotation()`. Attesters must verify
   the wasm-to-source match off-chain; "who attested what with which tool" is visible only from transaction
   history and published receipts.
7. **Instance-storage Map growth.** All receipts for all `(contract_id, wasm_hash)` pairs sit in one
   instance-storage `Map`, never pruned or archived. Soroban caps ledger-entry size and charges rent for
   instance storage; exact current limits were **not verified** here. The entry grows with every distinct
   pair and can eventually make the registry unusable, blocking upgrades (liveness).

### CLI, receipts and CI

- `guard verify` recomputes the report digest, wasm SHA-256, verdict, severity counts and tool version from
  the current source + wasm and fails on any mismatch ([docs/FEATURE-GUIDE.md](FEATURE-GUIDE.md) section 7).
  The digest binds `tool_version`, so a v2 receipt does not verify with v3.
- The composite action ([.github/actions/proofgate/action.yml](../.github/actions/proofgate/action.yml)) is
  a composite (line 105) that downloads the Linux binary and checks its `.sha256` from the same release
  (lines 107-121), runs scan/policy, uploads artifacts, and never broadcasts (the attestation step at lines
  194-219 only builds an offline receipt). The checksum protects against download corruption, not a
  compromised release account.
- Policy is enforced only in CI/CLI: waivers (mandatory reason and expiry) and `rules` overrides are read
  from the adopter's repo file, and the registry does not know which policy, if any, was applied
  ([docs/FEATURE-GUIDE.md](FEATURE-GUIDE.md) section 5 limits).

## 4. Attester selection, incentivisation and operations -- PROPOSED runbook

None of this section is implemented, contracted or funded; it proposes how an independent attester set
should be chosen and run if the project gets that far.

**Who and selection criteria (proposed).** Three independent ecosystem entities, security
reviewers/auditors, or maintainers of unrelated projects -- not the contract admin, not employees or
contractors of the deploying team for that upgrade, ideally from three different organisations or
jurisdictions. Criteria: public identity and verifiable track record; no role as admin or signer on the
guarded contract; no financial dependence on the deploying team for the upgrade under review; operational
reliability (documented key custody, response window, backup contact); signed conflict-of-interest
disclosure; agreement to publish receipts and to be rotated out for cause. At least two of the three should
read Rust/Soroban code well enough to check a diff by hand, because the scanner is heuristic and cannot be
the only review.

**Key custody.** One dedicated Stellar account per attester; key on a hardware signer or
isolated machine; never in CI, never in the adopter's GitHub secrets, never shared. Sign
offline where possible: re-run `guard verify` on the built wasm and reviewed source, then
broadcast `guard attest --broadcast` from the attester's own machine. Lost key -> declare
it and rotate; suspected compromise -> section 5 row 2.

**Public identity and records.** Publish the allowlist (`attesters()` on the registry), the operators behind
each key, a hardware/process summary, and every receipt JSON (`wasm_hash`, `report_digest`, `tool_version`,
`tool_binary_hash`) so anyone can recompute it. Record conflict disclosures and recusals.

**Compensation options (proposed, none agreed or funded).** (a) Ecosystem/SCF-funded
stipends, paid by the public-good budget rather than the team seeking approval --
preferred, lowest conflict; (b) per-attestation fees paid by the contracting team --
simple, but creates dependence on the gated party; (c) employer-sponsored time from
ecosystem organisations. Minimum safeguards for (b): no pay-on-pass or success fees, a
published fee schedule, a disclosed payer, and the right to decline or fail an attestation
without losing compensation.

**Conflict of interest.** Public register of attester employers, clients and
token/protocol holdings; mandatory recusal when conflicted (the other two can proceed, or
the conflicted attester rotates out); any gift or payment from a deployer disclosed.

**Removal.** Use the v2 rotation flow: one current attester proposes three new addresses
(distinct, none equal to the admin), a second approves, wait the `rotation_delay_ledgers`,
then any current attester applies. Old receipts from the removed key stop counting. There
is no admin-only removal, so if the attester set becomes unavailable the gate stalls.

**Key compromise.** With one key compromised, the two honest attesters propose, approve
and apply a rotation to drop it; during the delay the leaked key can still attest or
replace the pending proposal (griefing gap, section 3 item 3). With two keys compromised,
rotation authority is already lost; the only recourse is social: watch the pending
rotation on-chain and the eventual upgrade, alert users, and exit before the attacker
upgrades. **Roadmap (PLANNED):** move to 3-of-5 or add a separate rotation authority (for
example a 3-of-5 guardian set, or a rotation delay longer than the upgrade delay); add a
proposal bond or one-replacement rule to stop re-proposal griefing; emit events on
attest/propose/approve/apply. The guarded constructor hardcodes `MinQuorum = 2` and both
registries hardcode `MAX_ATTESTERS = 3`, so this needs new contract versions.

## 5. Threat table

| # | Threat | Likelihood / Impact | Current mitigation | Gap | Proposed fix (roadmap) |
| --- | --- | --- | --- | --- | --- |
| 1 | 2 attesters collude, or 2 keys are compromised, to pass a malicious wasm and rotate the third out | Low-Medium / Critical | 2 distinct allowlisted keys; admin excluded on the guarded path; rotation timelock and readable `pending_rotation()` give a visibility window; anyone can recompute the receipt | No stake, slashing or fraud proof; rotation authority equals quorum authority; no on-chain veto; attester independence cannot be proven on-chain | Recruit disclosed independent attesters; public monitoring of attest and rotation activity; new contract version with 3-of-5 quorum and/or guardian veto; rotation delay longer than the upgrade delay (PLANNED) |
| 2 | 1 attester key leaked or lost | Medium / High | Quorum still needs a second key; the other two attesters can rotate the leaked key out after the timelock; rotated-out receipts stop counting | During the delay the leaked key can still attest and can re-propose to reset approvals (griefing); any rotation needs the 2 honest keys; rotation authority = quorum authority | Rotation playbook with monitoring alerts; contract change so a 2-approval proposal cannot be silently reset (or a proposal bond); hardware-key custody training (PLANNED) |
| 3 | Attester offline or unavailable | Medium / Medium | 2-of-3 tolerates one unavailable attester; v2 rotation can replace a permanently offline key using the other two | No response SLA; no alerting; two unavailable attesters block all upgrades (liveness); v1's immutable allowlist cannot replace anyone | Publish response-window expectations; run an alert watcher on pending rotations and attestations; prefer the v2 registry for new deployments; consider 3-of-5 so two outages are tolerated (PLANNED) |
| 4 | Malicious or compromised admin / deployer | Medium / High | Guarded `upgrade()` requires quorum + delay; admin cannot attest on the guarded path and cannot rotate attesters; admin can only refuse to upgrade (liveness) or pick registry/attesters/delay at deployment | The deployer can choose three sockpuppet attester keys (distinct from admin) or `delay_ledgers = 0/1`; no on-chain independence check; a compromised admin key can pull the trigger as soon as quorum + delay exist | Enforce a minimum delay in the guarded constructor; publish a deployment checklist and a public attester-identity page; users and auditors must inspect `attesters()`, `delay_ledgers()` and `registry()` before trusting a deployment (PLANNED) |
| 5 | Registry instance-storage / rent growth | Medium over long time / High | Per-pair list is capped at 3 receipts and keyed by `(contract_id, wasm_hash)` | One never-pruned instance-storage `Map` for all pairs; every attest reads/writes the whole map; Soroban entry-size and rent limits (not verified here) can eventually be hit, bricking the gate; no events or receipt getters | Move receipts to per-key persistent storage with explicit TTL/archival; measure growth against current Soroban limits in a test; emit events; publish a migration path (PLANNED) |
| 6 | Failed attestation consumes a receipt slot | Medium / Medium | Duplicate and non-allowlisted attestations rejected; team can rebuild (new wasm hash) or deploy a new pair | A `pass=false` receipt takes one of 3 slots and cannot be replaced; two failed attestations make that hash unreachable; after rotation a full list blocks the new attester; no retraction | Allow an attester to replace/retract its own receipt, or cap only passing receipts, or add receipt expiry; verify before signing and document the "list full" rule for attesters (PLANNED) |
| 7 | CI / toolchain / supply-chain compromise | Medium / High | Release `.sha256` files; deterministic reports; `guard verify` recomputes from source + wasm; action never broadcasts; attester keys need not live in CI | Checksum comes from the same release; a compromised maintainer account, action tag, dependency or runner can produce a false pass; no independent build provenance | Pin actions by commit SHA; have attesters verify with a self-built or independently reproduced binary; publish build provenance/attestations for releases; least-privilege release accounts (PLANNED) |
| 8 | Scanner false negative or wasm-diff blind spot | Medium / High | Conservative name-based helper resolution; 10 rules; wasm public-interface diff as a second check; fixtures and real-scan reports record limits | Heuristic parser: no control-flow/data-flow, macro, trait, generic or module-path resolution; external helpers invisible; storage layout not recovered from wasm; one missed hazard can yield a passing receipt | Keep known limits visible; require a human diff review by attesters for high-value upgrades; add fixtures for macro/helper patterns; recommend formal tools or an audit for critical logic; never describe the scan as an audit (PLANNED) |
| 9 | Policy bypass by editing config | Medium / Medium | Reviewed JSON with strict schema validation, mandatory waiver reasons, expired waivers reported, deterministic `policy_digest`; waivers appear as SARIF suppressions and in the summary | Whoever can edit the PR can lower `fail_on`, disable rules, add waivers, or delete the action step; the on-chain receipt does not bind `policy_digest`; waivers are not enforceable on-chain | Require CODEOWNERS/branch protection on `proofgate.json` and workflow files; add `policy_digest` to a future receipt/attestation schema and have attesters check it; publish an example hardened workflow (PLANNED) |
| 10 | Off-chain receipt mismatch or `admin_id` spoofing | Medium / Medium | Guarded contract always passes its stored admin; `guard verify` fails on any tampered field; receipts name `contract_id`, `admin_id`, `wasm_hash` | Registry reads (`passing_count`, `upgrade_allowed`) trust the caller's `admin_id`; a frontend or script can show a misleading count; on-chain receipts expose no contents getter and no events | Read quorum through the guarded contract's immutable `registry()`/`admin()`; require `guard verify` before publishing any receipt; add receipt views/events and read-only helpers in a new registry version (PLANNED) |

## 6. Explicitly out of scope

- Formal verification, fuzzing, symbolic execution and business-logic review; Proofgate
  is not an audit and has not been audited externally.
- Economic security: no token, stake, bond, slashing or fraud-proof mechanism exists;
  attester honesty rests on selection, reputation and disclosure.
- Custody of admin or attester keys (no Proofgate key service exists), recovery of a lost
  admin key, and compromise of the Stellar network, Soroban host, SDK, `rustc`/Cargo
  toolchain or GitHub.
- Privacy of contract source submitted to CI, and the legal/regulatory treatment of paid
  attestations.
- Recovering storage layouts from wasm, on-chain enforcement of policy waivers, ZK
  proofs, a hosted write service or attestation backend, and mainnet deployment/operations.

## 7. Honest status

- This is an analysis plus a proposed runbook; the runbook is not implemented and no
  attester has been recruited, paid or rotated outside the testnet proofs.
- **No external audit** of the contracts, CLI, action, schemas or dashboard has been
  performed. The only executed evidence is the repo's own unit tests, CI and testnet
  proofs ([e3](verification/e3-testnet-delay-proof.md),
  [e4](verification/e4-attester-rotation-proof.md),
  [v3](verification/v3-project-policy.md)).
- Deployments are testnet only; the production preset is configuration only. As of
  2026-12-25 there are zero external users and no funding. All "PLANNED" items are
  proposals, not started; the contract changes they need (3-of-5 quorum, minimum delay,
  receipt replacement/views, events) do not exist in the shipped wasm.

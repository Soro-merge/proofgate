# Design: timelocked attester rotation (registry v2) — post-v1 E4

Status: implemented in `contracts/registry-timelock` (new crate; registry v1 in
`contracts/registry` is untouched). Design date: 2026-12-19.

## 1. Problem

The v1 attestation registry pins exactly three attester addresses at construction with no
rotation. That makes the gate un-capturable by the admin, but it also means:

- a lost or compromised attester key can never be removed from the quorum set;
- a team cannot rotate keys after a security incident or personnel change;
- operational reality (key ceremonies, hardware loss) makes immutable sets unusable long-term.

## 2. Threat model

| # | Threat | Required behavior of v2 |
| --- | --- | --- |
| T1 | The guarded contract's admin tries to add themselves or collaborators as attesters | Admin is not on the allowlist, so they cannot propose, approve or apply a rotation. New attester addresses equal to the admin are rejected in both `propose_rotation` and `apply_rotation`. |
| T2 | One attester key is compromised | The two honest attesters can propose (1) + approve (2) = quorum, rotate the compromised key out, and its **existing receipts stop counting** toward quorum. |
| T3 | Two attester keys are compromised | Those two can rotate the third out. This is inherent to a 2-of-3 policy: rotation authority equals quorum authority. The timelock does not prevent this; it only gives outsiders a visible window (on-chain pending rotation) to react. Stated honestly — no claim that v2 survives a 2-of-3 compromise. |
| T4 | Ambush rotation: propose and apply in the same ledger to swap the gate before anyone notices | `apply_rotation` requires `current_ledger >= proposed_ledger + rotation_delay_ledgers` (constructor-configured, >= 1). The pending request is readable on-chain the whole time. |
| T5 | Stale attestations from removed attesters keep satisfying quorum | v2 `passing_count` / `upgrade_allowed` count only receipts whose attester is on the **current** allowlist. A rotated-out attester's old receipts stop counting. (This is a deliberate behavior change vs v1, documented in section 6.) |
| T6 | Rotation proposal spam / races | One pending request at a time. A new `propose_rotation` replaces the pending one and **resets approvals** (fresh 2-of-3 always required). |

## 3. Decisions

1. **Who can rotate:** only current allowlisted attesters. Proposal needs 1 attester signature;
   approval needs a second distinct attester signature (2-of-3, matching the upgrade quorum);
   applying needs one allowlisted attester signature after the delay.
2. **Timelock:** `rotation_delay_ledgers` is a constructor argument (>= 1). Production preset:
   `17280` ledgers (~24h). The live testnet proof uses a scaled value (`30` ledgers ~2.5 min)
   so the before/after behavior is observable.
3. **New-set invariants** (checked at propose AND at apply): three distinct addresses, none
   equal to the `admin_id` supplied in the call. Keeping a current attester in the new set is
   allowed (partial rotation).
4. **Backwards compatibility:** `attest`, `passing_count`, `upgrade_allowed`, `receipt_count`
   keep the exact v1 signatures, so the existing guarded contract can point at a v2 registry
   with no code change. New functions: `propose_rotation`, `approve_rotation`, `apply_rotation`,
   plus read-only `pending_rotation` and `attesters`.
5. **What rotation does NOT touch:** recorded receipts are never deleted (they are history);
   the admin storage key is never rotated; the upgrade policy (2-of-3 + review delay) lives in
   the guarded contract and is unchanged.
6. **Known limitation (carried from v1, now more relevant):** `admin_id` is caller-supplied in
   `attest`/rotation calls. The registry cannot know the guarded contract's real admin; the
   anti-self-attestation check is only as good as the honest `admin_id` argument. Independent
   verification (recomputing receipts via `guard verify`) is the mitigation, same as v1.

## 4. State

```text
DataKey::Admin, Attester1..3, Receipts          (as v1)
DataKey::RotationDelay   u32                    constructor-configured, >= 1
DataKey::PendingRotation Option<RotationRequest>
RotationRequest { new_a1, new_a2, new_a3: Address, approvals: Vec<Address>, proposed_ledger: u32 }
```

## 5. Flow

```text
propose_rotation(proposer, n1, n2, n3, admin_id)
  proposer allowlisted + require_auth; n1,n2,n3 distinct and != admin_id
  -> PendingRotation { new set, approvals=[proposer], proposed_ledger=now }

approve_rotation(approver, admin_id)
  approver allowlisted + require_auth; pending exists; approver not already in approvals
  -> approvals.push(approver)

apply_rotation(caller, admin_id)
  caller allowlisted + require_auth; pending exists; approvals >= 2 distinct allowlisted
  (re-checked, not trusted); current_ledger >= proposed_ledger + rotation_delay
  new set re-validated (distinct, != admin_id)
  -> Attester1..3 = new set; PendingRotation = None
```

## 6. Behavior change vs v1 (honest)

- v1 `passing_count` counts any non-admin passing receipt; v2 counts only receipts from
  currently-allowlisted attesters. For a never-rotated v2 registry the two are identical.
- After a rotation, quorum must be re-formed from the **new** allowlist for future upgrades.
  Old receipts alone no longer reach quorum. This is the point of the feature.

## 7. Test matrix (implemented as unit tests in the crate)

1. Constructor rejects duplicate attesters and attester == admin; rejects delay 0.
2. Non-allowlisted propose/approve/apply → rejected.
3. Admin (non-attester) propose/approve/apply → rejected.
4. Propose with duplicate new addresses or new address == admin → rejected.
5. Apply before delay → rejected; apply after delay → allowlist rotated, pending cleared.
6. Apply with only 1 approval → rejected; forged double-approval by same key → rejected.
7. Receipt from rotated-out attester no longer counts after rotation (T5).
8. Attest/receipt_count/upgrade_allowed behave exactly as v1 for a never-rotated registry.

## 8. Deployment & live proof plan

- Production preset: `deployments/presets/production.json` gains a `registry_v2` entry with
  `rotation_delay_ledgers: 17280`. Configuration only; no mainnet deployment.
- Testnet proof (scaled `rotation_delay_ledgers = 30`): deploy v2 registry + guarded contract
  pointing at it; attest 2-of-3 for the candidate; propose rotation to a set that replaces
  attester3; approve with attester2; apply before delay (rejected); wait; apply (accepted);
  verify `attesters()`, that attest by the removed key now fails, and that the upgrade gate
  still enforces quorum + delay.

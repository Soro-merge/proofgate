# Design: registry v3 hardening (G5) — bound admin, receipt caps, separate rotation authority, events

Status: **IMPLEMENTED, UNIT-TESTED AND DEPLOYED LIVE ON STELLAR TESTNET on
2026-12-31.** The additive contract crates `contracts/registry-hardened` and
`contracts/guarded-v2`, their tests and the new wasm artifacts in
[`contracts/prebuilt-v3/`](../../contracts/prebuilt-v3) are built, merged to
`main` and deployed in a new testnet deployment recorded in
[`deployments/testnet-v3.json`](../../deployments/testnet-v3.json) and
[`docs/evidence/testnet-v3.md`](../evidence/testnet-v3.md). The frozen v1/v2
contract sources, the deployed testnet v1/v2 contracts, the prebuilt wasms in
[`contracts/prebuilt/`](../../contracts/prebuilt) and the v1 deployment record
were **not modified**. Line numbers in the problem analysis below cite the
frozen shipped files as they exist on `main`; the implementation notes at the
end describe the new crates and the live testnet result.

Related: [docs/threat-model.md](../threat-model.md) Â§3 gaps 1â€“7 (the code
findings this plan answers), the shipped rotation design
[attester-rotation-timelock.md](attester-rotation-timelock.md), the live
rotation proof [e4](../verification/e4-attester-rotation-proof.md), and the
storage-growth research note
[registry-storage-growth.md](../research/registry-storage-growth.md) (written
by a parallel worker; covers per-key persistent receipts, entry-size and rent
measurements — its exact limits were not verified there and must not be
claimed here).

## 1. Problem (what the shipped code does today)

Four defects in the shipped registries, each cited to the exact line:

1. **`admin_id` is caller-supplied; the stored admin is never read.**
   Registry v1 stores the constructor `admin` at
   [contracts/registry/src/lib.rs](../../contracts/registry/src/lib.rs) line
   48 (`DataKey::Admin`, enum variant line 15) but no function ever reads it.
   Every entrypoint takes `admin_id` as an argument instead: `attest` line 87,
   `passing_count` line 123, `upgrade_allowed` line 149. The self-attestation
   check `assert!(attester != admin_id, ...)` (line 93) and both quorum filters
   `r.pass && r.attester != admin_id` (lines 132, 164) are therefore only as
   strong as the argument the caller passes. Registry v2 is the same:
   [contracts/registry-timelock/src/lib.rs](../../contracts/registry-timelock/src/lib.rs)
   stores `Admin` at line 86 (variant line 37) and reads it nowhere; the
   `admin_id` parameter appears in `propose_rotation` (line 156),
   `approve_rotation` (line 182), `apply_rotation` (line 209), `attest`
   (line 270), `passing_count` (line 308) and `upgrade_allowed` (line 334);
   the self-attestation check is line 276 and the quorum filters are lines
   317 and 346. The guarded path is safe only by convention: the guarded
   contract passes its own stored admin
   ([contracts/guarded/src/lib.rs](../../contracts/guarded/src/lib.rs) line
   81), so an admin's receipt never counts *there* — but off-chain readers
   must pass the real admin themselves, and the rotation rule "new attester !=
   admin" (`validate_new_set`, v2 lines 137â€“146) is checked against whatever
   `admin_id` the approvers signed with. The existing test
   `lying_admin_id_can_only_fail_apply_never_seat_the_admin`
   ([contracts/registry-timelock/src/test.rs](../../contracts/registry-timelock/src/test.rs)
   lines 323â€“337) covers a mismatched caller, not a quorum that consistently
   lies — and such a quorum already holds rotation authority (defect 2).
2. **Rotation authority equals quorum authority (2-of-3).** Rotation uses the
   same allowlisted attesters as the upgrade quorum: `MIN_ROTATION_APPROVALS
   = 2` (v2 line 62) and propose/approve/apply all require a currently
   allowlisted signer (lines 158â€“162, 183â€“187, 210â€“211). Two compromised or
   colluding attesters can pass any artifact *and* rotate the third out; the
   timelock (lines 232â€“243) only makes this visible. Threat-model gap 2 and
   rotation design T3 state this honestly; the fix is a separate authority.
   Compounding it, a new proposal replaces the pending one and resets
   approvals (lines 165â€“176; test `re_proposal_resets_approvals`, test.rs line
   227), so one leaked key can grief an honest rotation during the delay
   (threat-model gap 3).
3. **Receipt slots are consumed by failed attestations.** `attest` enforces
   `list.len() < MAX_ATTESTERS` *before* looking at `pass` (v1 line 99, v2
   line 282), and the duplicate check (v1 lines 100â€“105, v2 lines 283â€“288)
   forbids the same attester from retrying. Consequences: a `pass=false`
   receipt burns one of the 3 slots permanently; two failed attestations make
   that wasm hash unreachable for the whole allowlist; after a rotation a full
   list blocks the new attester too (observed on testnet:
   [e4](../verification/e4-attester-rotation-proof.md) lines 97â€“102,
   "attestation list full"). Only a rebuild (new wasm hash) resets it.
4. **No receipt contents getter and no events.** Both registries expose only
   aggregate counts — `receipt_count` (v1 lines 180â€“186, v2 lines 363â€“369) —
   plus v2's `attesters()` (lines 113â€“122), `rotation_delay()` (lines
   125â€“130) and `pending_rotation()` (lines 133â€“135). Nobody can read back
   *who attested what with which tool* from the chain; that lives only in the
   off-chain receipt JSON checked by `guard verify`. Neither registry emits a
   single event (threat-model gap 6).

Adjacent defect to fix in the matching guarded contract: the constructor
accepts `delay_ledgers = 0` or `1` without complaint (guarded lines 30â€“37;
`MinQuorum = 2` is hardcoded at line 36; the production value `17280` is a
deployment preset only — threat-model gap 4).

## 2. Design changes

### D1 — Bind the stored admin; drop caller-supplied `admin_id`

Two candidate mechanisms:

- **Option A (recommended): pull the admin from the guarded contract.** The
  registry calls `<contract_id>.admin()` at check time. The guarded contract
  already exposes exactly this getter
  ([contracts/guarded/src/lib.rs](../../contracts/guarded/src/lib.rs) lines
  43â€“46), it is immutable (no setter exists), and a future admin rotation
  would be picked up automatically. Fail-closed: if the target exposes no
  `admin()` export, the cross-contract call errors and the attestation/gate
  fails. Cost: one cross-contract invocation per `attest`/`upgrade_allowed`.
  Implementation must pin the exact soroban-sdk 29 mechanics (whether the
  registry can invoke an arbitrary `contract_id` without extra auth setup) in
  a unit test before the design is marked implemented.
- **Option B: push-binding map.** New `DataKey::Admins: Map<Address, Address>`
  plus a `bind_admin(contract_id)` entrypoint that only the guarded contract
  itself can call for its own address (verified through the Soroban auth
  model). Avoids per-call cross-contract invocation but adds a registration
  flow, a new storage key, and a re-binding path for future admin rotation —
  more surface, more state.

New (v3) entrypoints read the bound admin internally; the `admin_id`
parameter is removed from `attest`, `passing_count`, `upgrade_allowed` and all
rotation calls. For compatibility with the frozen callers (section 4) the old
signatures stay as deprecated shims that **verify** the supplied `admin_id`
against the bound admin and abort on mismatch — never silently ignore it, or
the frozen `guard 3.0.0` CLI ([crates/guard/src/chain.rs](../../crates/guard/src/chain.rs)
lines 34â€“36, 82â€“94, which pass `--admin_id`) could attest under a wrong claim.

### D2 — Separate receipt cap and replacement for failed attestations

Fixes defect 3 (v1 line 99, v2 line 282 consume slots regardless of `pass`):

- The `MAX_ATTESTERS` cap (v1 line 35, v2 line 61) counts **only passing**
  receipts. Failed receipts (`pass=false`) never consume a quorum slot.
- An attester may **replace their own failed receipt** in place (same
  `(contract_id, wasm_hash)` key): re-attesting with `pass=false` updates the
  existing entry (ledger refreshed) instead of tripping the duplicate check
  (v1 lines 100â€“105, v2 lines 283â€“288). This is the "verify before signing,
  retry after fixing" path.
- **Passing receipts are immutable** — no retraction. A retraction path would
  let a colluding pair dissolve an existing quorum after the fact and muddies
  the "quorum formed at ledger L" guarantee that the guarded delay check
  depends on (guarded lines 94â€“100).
- Optional `retract_failed(contract_id, wasm_hash)` for the attester to
  explicitly withdraw a failed receipt (keeps the list clean); low priority,
  decision point in section 6.

Interaction with storage: failed receipts still grow the receipt map, so D2
must land together with the per-key persistent-storage change in
[registry-storage-growth.md](../research/registry-storage-growth.md)
(threat-model gap 7), or the growth problem simply moves.

### D3 — Distinct rotation authority vs quorum authority

Fixes defect 2 (and the griefing part of defect 3):

- New constructor argument: a **guardian set** `g1..g3` (3 distinct addresses,
  none equal to the admin, none required to be attesters), stored under new
  `DataKey::Guardian1..3`. Rotation becomes a **2-of-3 guardian** quorum,
  structurally separate from the 2-of-3 attester quorum. Threat-model Â§4
  already proposes this direction ("separate rotation authority â€¦ needs new
  contract versions").
- `propose_rotation` stays attester-callable (an attester who spots a
  compromise can start the process) **or** becomes guardian-only — decision
  point in section 6; the recommended variant is: propose = 1 attester or 1
  guardian, approve/apply = 2 distinct guardians, so a fully compromised
  attester pair can never rotate anyone out on its own.
- Anti-griefing rule replacing the silent replace-reset (v2 lines 165â€“176):
  a pending proposal with **at least one approval from a non-proposer cannot
  be replaced** (only the proposer or a guardian can cancel it), or a small
  proposal bond is required to re-propose. One of the two; decision point.
- The rotation delay stays constructor-configured `>= 1` (v2 line 85) and is
  re-checked at apply (lines 232â€“243); the v3 plan additionally requires the
  guarded side to enforce a **minimum** delay (D5), so the reaction window
  cannot be deployed at 0/1 ledgers.

### D4 — Receipt getters and events

Fixes defect 4:

- `receipts(contract_id, wasm_hash) -> Vec<Receipt>` — full contents getter
  (attester, pass, tool_version, ledger per receipt), plus
  `admin() -> Address` and `guardians() -> Vec<Address>` getters so off-chain
  readers never have to supply the admin themselves. If the storage-growth
  work moves receipts to per-key persistent storage, add a paginated
  `receipts_page(contract_id, wasm_hash, start, len)` alongside it.
- Soroban events (`env.events().publish(...)`), one per state change:
  `Attested { contract_id, wasm_hash, attester, pass, tool_version, ledger }`,
  `RotationProposed { new_a1..a3, proposer, proposed_ledger }`,
  `RotationApproved { approver, approvals }`, `RotationApplied { old/new sets }`,
  and `UpgradeAllowed { contract_id, wasm_hash, quorum_ledger }` emitted by
  `upgrade_allowed` when it returns true. Events are transaction-metadata
  observability (indexers, monitoring alerts per threat-model row 5), **not**
  stored state and not a substitute for the getters.

### D5 — Matching guarded contract (minimum delay)

A `guarded-v2` crate (new; the frozen `contracts/guarded` stays untouched):

- Constructor validates `delay_ledgers >= 1` (and the deployment checklist
  recommends the production preset `17280`; a hard on-chain floor above 1 is
  a policy choice — decision point, section 6).
- `upgrade()` keeps the same shape (guarded lines 64â€“103) but calls the v3
  registry without `admin_id` (D1), and `MinQuorum` becomes a constructor
  argument bounded `1..=MAX_ATTESTERS` instead of the hardcoded `2` (line 36)
  so a future 3-of-5 quorum (threat-model Â§4) does not need another rewrite.

## 3. State and flow (v3 sketch)

```text
DataKey::Admin, Attester1..3, Guardian1..3, Receipts (per-key persistent, see growth doc),
RotationDelay, PendingRotation
Receipt { attester, pass, tool_version, ledger }            (unchanged shape)
RotationRequest { new_a1..a3, approvals, proposed_ledger }  (unchanged shape)

attest(attester, contract_id, wasm_hash, pass, tool_version)          # no admin_id
  bound_admin = <contract_id>.admin()                                 # D1 option A
  attester allowlisted; attester != bound_admin; attester.require_auth()
  cap counts passing receipts only; own failed receipt replaced in place
  event Attested

propose/approve/apply_rotation(...)                                   # guardian authority (D3)
receipts(...)/receipts_page(...), admin(), guardians(), attesters()   # D4 getters
```

## 4. Compatibility matrix

Callers that exist today, against each registry version. "Frozen" callers
cannot be changed (prebuilt wasms, published CLI, DoraHacks record).

| Caller | v1 registry (frozen) | v2 registry-timelock (frozen) | v3 hardened (planned) |
| --- | --- | --- | --- |
| Frozen guarded v1/v2 prebuilt wasm — `upgrade_allowed(contract_id, wasm_hash, admin_id, min_quorum)` (guarded lines 76â€“89) | works | works (v2 kept the v1 signature, lib.rs doc lines 5â€“7) | **only via the deprecated 4-arg shim** that verifies `admin_id` against the bound admin (D1); without the shim the frozen wasm breaks (arg-count mismatch) |
| `guard 3.0.0` CLI `attest --broadcast` — 6-arg `attest` incl. `--admin_id` (chain.rs lines 34â€“36, 82â€“94) | works | works | only via the deprecated 6-arg shim (same verify-don't-ignore rule); a `guard 3.1/4.0` release drops `--admin_id` |
| Future guarded-v2 (D5) | n/a | n/a | works with the new no-`admin_id` entrypoints |
| Dashboard / off-chain readers calling `passing_count(contract_id, wasm_hash, admin_id)` | works (caller-supplied admin — the defect) | works (same) | shim keeps working; new callers use `admin()` + no-arg forms |
| New getters/events (`receipts`, `admin`, `guardians`, events) | absent | absent | additive only — no existing caller breaks |
| Rotation callers (v2 5-arg `propose_rotation` etc.) | n/a (v1 has none) | works | v3 rotation moves to guardian authority; v2-style attester-only approve/apply is **removed** (that is the point of D3) — a v2 pending proposal does not survive migration (fresh deployment, no on-chain state carry-over) |

Consequence: **v3 is a fresh testnet deployment, not an in-place upgrade of
the deployed contracts.** The deployed v1 registry (`CBEQFVNL5...`) and
guarded (`CDUQ4WEW...`) keep serving the frozen record untouched.

## 5. Snapshot / test changes

- **New crate** `contracts/registry-hardened` (+ `contracts/guarded-v2`),
  added to the workspace `members` in [Cargo.toml](../../Cargo.toml). The
  existing crates keep their frozen contract source and prebuilt wasms. Test
  counts as of 2026-12-29: v1 has 3 tests
  ([contracts/registry/src/test.rs](../../contracts/registry/src/test.rs)); v2 has
  23 tests
  ([contracts/registry-timelock/src/test.rs](../../contracts/registry-timelock/src/test.rs);
  the 2026-12-29 P5.6 batch added 2 characterization tests plus 2 snapshot JSONs,
  both recorded as new files — the pre-existing tests and snapshots are untouched).
  The repo holds 28 contract snapshot JSON fixtures under `contracts/`; the new
  crate adds its own snapshots and does not modify existing ones. The `guard` CLI
  fixtures and `crates/guard/tests/cli.rs` are unaffected (the CLI never calls the
  registries in tests).
- New tests, mapped to the defects (each one is the acceptance criterion for
  the matching change):
  1. D1: attest/`upgrade_allowed` with a lying `admin_id` shim argument aborts
     on mismatch; the bound admin (not the argument) decides self-attestation
     and quorum filtering; a receipt from the real admin never counts even if
     the caller claims a different admin (replaces the coverage gap left by
     test.rs lines 323â€“337).
  2. D1 option A: registry successfully reads `<contract_id>.admin()` via
     cross-contract call; a target without an `admin()` export fails closed.
  3. D2: three failed attestations + two passes still reach quorum (the v1/v2
     "list full" dead-end is gone); the same attester replaces its own failed
     receipt in place; a passing receipt cannot be retracted or overwritten.
  4. D3: attesters cannot propose-approve-apply a rotation among themselves
     when guardians exist; 2-of-3 guardians can; delay enforced; a proposal
     with one non-proposer approval cannot be silently replaced (or the bond
     rule, per the chosen variant).
  5. D4: `receipts()` returns full contents; every state change emits its
     event (asserted via `env.events()`); `admin()`/`guardians()` getters.
  6. D5: guarded-v2 constructor rejects `delay_ledgers = 0`; `MinQuorum`
     bounds enforced; end-to-end upgrade gate still enforces quorum + delay.
  7. Storage: per-key persistent receipt storage round-trips and the growth
     measurements from
     [registry-storage-growth.md](../research/registry-storage-growth.md) are
     reproduced in a test (entry-size/rent limits verified there, not assumed
     here).
- Regression bar: every shipped v1/v2 behavior the frozen record depends on
  (quorum ledger semantics, `receipt_count`, allowlist rules) is re-tested in
  the new crate so the frozen contracts' guarantees are provably preserved by
  the new code paths that reuse them.

## 6. Open decisions (before implementation starts)

1. D1 option A (pull `<contract_id>.admin()`) vs option B (push-binding
   map) — recommendation: A, pending the sdk-29 auth-mechanics test.
2. D3: propose right (attester-or-guardian vs guardian-only) and the
   anti-griefing rule (no-replace-after-first-approval vs proposal bond).
3. D2: ship `retract_failed` or not.
4. D5: on-chain minimum delay floor (`>= 1` vs a higher production floor) and
   whether `MinQuorum` stays 2 for the v3 record or opens to 3-of-5 now.
5. Version/naming: `registry-hardened` crate name and whether the guarded
   counterpart is `guarded-v2`.

## 7. Redeploy plan (testnet only — PLANNED, not executed)

To be run **after** the code above exists and its tests pass; testnet only,
no mainnet, no changes to the frozen v1 record:

1. Build the new wasms (`cargo build --target wasm32v1-none --release -p
   registry-hardened -p guarded-v2`) and record the new SHA-256 hashes; the
   existing [contracts/prebuilt/](../../contracts/prebuilt) files stay frozen
   — new artifacts go to a new directory (e.g. `contracts/prebuilt-v3/`) so
   the v3.0.0 release assets are untouched.
2. Deploy to testnet: new registry-hardened (admin, 3 attesters, 3 guardians,
   rotation delay), then guarded-v2 pointing at it (admin, registry, delay
   preset; production preset `17280` from
   [deployments/presets/production.json](../../deployments/presets/production.json)
   stays configuration-only).
3. Prove the gate end-to-end on testnet mirroring the v1 proof
   ([docs/evidence/testnet.md](../evidence/testnet.md)): blocked unattested
   upgrade (simulation error, no tx), 2-of-3 attestations (including one
   failed-then-replaced receipt to exercise D2), quorum + delay upgrade, a
   guardian rotation with the delay window, and a lying-`admin_id` shim call
   rejected (D1).
4. Update [deployments/testnet.json](../../deployments/testnet.json)
   **additively**: new keys for the v3 registry/guarded contract IDs, wasm
   hashes and tx hashes. The existing v1 fields (`registry_contract_id`,
   `guarded_contract_id`, `attestation_txs`, `quorum_ledger`, ...) must not be
   rewritten — they are cited by
   [docs/evidence/testnet.md](../evidence/testnet.md),
   [docs/submission.md](../submission.md) and the DoraHacks Build 55387 page.
5. Record the run (commands, hashes, explorer links) in a new evidence file
   (e.g. `docs/verification/v4-registry-hardening.md`), update ROADMAP G5/G12
   statuses only from real outputs, and refresh the dashboard manifest only
   if a new bundle is added.

## 8. Explicit frozen statement

At the time of the original design (before implementation), no contract source
file, prebuilt wasm, deployment record, release asset or frozen evidence file
was changed. The frozen v1/v2 artifacts remain in that state:
`contracts/registry`, `contracts/registry-timelock`, `contracts/guarded`,
`contracts/candidate`, `contracts/prebuilt/*.wasm`, `deployments/testnet.json`
and `docs/evidence/testnet.md` are byte-identical to the v3.0.0 record, and the
deployed testnet contracts keep running the frozen wasms.

## 9. Implementation notes (2026-12-29)

The G5 work was delivered additively in two new workspace crates:

- `contracts/registry-hardened` — D1â€“D4 and events. Receipts are stored per
  `(contract_id, wasm_hash)` pair in persistent storage with TTL extension, so
  failed receipts no longer consume the three-attester cap. Failed receipts can
  be replaced in place by the same attester (`FailedReceiptReplaced`) or
  explicitly deleted (`retract_failed`, `FailedReceiptRetracted`); passing
  receipts are immutable. Rotation is governed by a separate three-address
  guardian set, and a rotation proposal carries its proposer.
- `contracts/guarded-v2` — D5: validates `1 <= min_quorum <= 3` and
  `delay_ledgers > 0` in the constructor, requires the stored admin's auth,
  calls `upgrade_allowed_for(contract_id, wasm_hash, admin, min_quorum)` on the
  configured registry (passing its own stored admin), enforces the returned
  `quorum_ledger + delay_ledgers` boundary, then calls
  `update_current_contract`. Passing its own stored admin avoids the Soroban
  contract-re-entry error that the first live deployment hit when the registry
  tried to call back into `guarded-v2.admin()` while `guarded-v2.upgrade` was
  executing.

**ABI adaptation decision.** Soroban `#[contractimpl]` exports have a fixed
arity per symbol, so the old admin-argument signatures and the new bound-admin
signatures cannot share a symbol. The original names `attest` (6 args),
`passing_count` (4 args) and `upgrade_allowed` (5 args including
`min_quorum`) are kept as compatibility shims with the original arity: each
calls `<contract_id>.admin()` and aborts when the caller-supplied `admin_id`
does not match. New code uses the no-admin entrypoints `attest_bound`,
`passing_count_bound` and `upgrade_allowed_bound`, each pulling the target's
current `admin()` fresh. For the in-flight upgrade path, `guarded-v2` passes
its own stored admin to `upgrade_allowed_for`, because pulling `admin()`
from the guarded contract during its own `upgrade` is rejected as contract
re-entry. External callers of `upgrade_allowed_for` only get a read-only
advisory report.

**Verification.** 54 new unit tests (43 in `registry-hardened`, 11 in
`guarded-v2`) pass, and the full workspace suite is re-run after the live
re-entry fix. `cargo fmt --all --check` and `cargo clippy --workspace
--all-targets -- -D warnings` pass. The final wasm artifacts and their SHA-256
hashes are recorded in `contracts/prebuilt-v3/README.md`. They were built with
`stellar 30.1.0`; a plain native `cargo build` of the dylibs is not used
because this Windows MinGW toolchain cannot link the large native cdylib
(`export ordinal too large`). The build is reproducible with `stellar contract
build` from each crate directory.

## 10. Live testnet deployment (2026-12-31)

A first deployment on 2026-12-31 exposed a live re-entry failure: the guarded
contract's `upgrade` called `upgrade_allowed_bound`, which called
`guarded-v2.admin()` while `guarded-v2` was executing, and the host rejected it
with `Contract re-entry is not allowed`. The two crates were rebuilt with
`upgrade_allowed_for` and redeployed. The final pair:

- `registry-hardened`: `CDINC6JF6JAIAAQDXIPTX3XGVSJ7CCFAJLYLVXXKY3XA4JIINWCKL3RM`
- `guarded-v2` proof contract: `CBL24H4MXZWOTCRD4D7LLPPMIJOR7PNNQEYULRF4WFUQ63RWINXMKJNC`
  (upgraded by tx `32034812dad49504b447a39abaae5d342268bf465c84896a034579f5132c86ab`
  after two attestations and the 60-ledger review delay)
- active `guarded-v2` instance: `CBFV3DBEMFUBJ3XGPQKW27GSWKE2ZERNG2H57ODEGZC44WF2GGXA2YAK`
- unattested upgrade refused in simulation; quorum ledger `6538364`; earliest
  upgrade ledger `6538424`; upgrade executed at ledger `6538437`.

All real transaction hashes and the superseded first-deploy addresses are in
[`deployments/testnet-v3.json`](../../deployments/testnet-v3.json) and
[`docs/evidence/testnet-v3.md`](../evidence/testnet-v3.md). No mainnet
deployment and no external audit yet.

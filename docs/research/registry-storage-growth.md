# G12 research — registry receipt-map storage growth and rent characterization (2026-12-29)

Status: **analysis plus characterization tests.** The two tests cited here were added
to `contracts/registry-timelock/src/test.rs` (section "G12 storage-growth
characterization") and run with `cargo test -p registry-timelock` on 2026-12-29:
**23 passed, 0 failed** (21 pre-existing + 2 new; no existing snapshot changed).
This is **not** an audit, and it measures **no rent or fees on-chain**: exact Soroban
rent limits, fee figures and the current per-ledger-entry size cap were **not
verified on-chain** for this repo (same caveat as [../threat-model.md](../threat-model.md)
gap 7 / threat 5 and [ROADMAP.md](../../ROADMAP.md) item G12). Cost figures in
section 3 are XDR wire-shape **estimates**, clearly labeled.

Related: receipt-map growth is threat 5 / gaps 5-7 in
[../threat-model.md](../threat-model.md); the failed-attestation slot behavior was
already observed live on testnet in
[../verification/e4-attester-rotation-proof.md](../verification/e4-attester-rotation-proof.md)
section 6 ("attestation list full"); the rotation semantics are designed in
[../design/attester-rotation-timelock.md](../design/attester-rotation-timelock.md);
the planned storage redesign is
[../design/v5-registry-hardening.md](../design/v5-registry-hardening.md) (titled
"registry v3 hardening (G5)", which links back to this note); and
[wasm-storage-layout.md](wasm-storage-layout.md) shows the internal storage layout
is **not** recoverable from compiled wasm, so off-chain readers cannot reconstruct
the map from an artifact alone.

## 1. Question and short answer

**Question:** how does the registry receipt store grow, what does one entry cost,
and does a failed attestation make it worse?

**Short answer:**

- All receipts for all `(contract_id, wasm_hash)` pairs live in **one instance
  storage entry**: a single `Map<(Address, BytesN<32>), Vec<Receipt>>` under
  `DataKey::Receipts`. Growth is **unbounded in the number of distinct pairs** and
  is **never pruned, archived or deleted** in either registry (v1 or v2).
- Each pair holds **at most 3 receipts** (`MAX_ATTESTERS = 3`), but a
  `pass=false` receipt consumes a slot exactly like a passing one, so failures
  make a pair permanently un-quotable **and** still grow the map.
- Every `attest` reads the **whole map**, appends to one pair's list, and writes
  the **whole map back** — the write cost grows with the total number of distinct
  pairs ever attested, not with the pair being attested.
- Exact rent/size limits: **not verified on-chain here**. The practical risk is
  liveness (threat 5): if the single entry eventually exceeds the network's
  (unverified) entry-size cap or the write becomes cost-prohibitive, `attest`
  fails and **new** hashes can never reach quorum.

## 2. Measured behavior (what the new tests pin)

Both tests live at the end of
[contracts/registry-timelock/src/test.rs](../../contracts/registry-timelock/src/test.rs)
and use the existing `setup()`/`attest_pass` helpers and `RegistryClient`.

### (a) `receipts_grow_unboundedly_with_distinct_pairs`

Attests **20 distinct pairs** (4 generated guarded-contract ids × 5 distinct
`BytesN<32>` wasm hashes), one passing receipt each from `a1`. Asserts:

- every fresh `attest` returns passing count `1` and `receipt_count == 1`
  immediately after the write;
- **all 20 pairs coexist**: after all 20 writes, every pair still reports
  `receipt_count == 1` (later writes rewrote the whole map but did not clobber
  earlier keys);
- an unrelated pair still reports `0`.

Snapshot artifact (auto-created, new file only):
`contracts/registry-timelock/test_snapshots/test/receipts_grow_unboundedly_with_distinct_pairs.1.json`
— 83,372 bytes. Counting the `"key": {"vec": [address, bytes] ...}` structures
inside that snapshot finds **exactly 20 unique `(contract_id, wasm_hash)` map
keys across 4 distinct contract ids**. For scale, the pre-existing single-pair
3-receipt tests snapshot at ~12–18.6 KB
(`new_attester_can_attest_after_rotation.1.json` 12,031 B;
`failed_attestations_...1.json` 18,586 B;
`rotation_after_delay_rotates_allowlist_and_drops_removed_receipts.1.json`
18,622 B). Caveat: snapshot JSON size includes auth/transaction records for
every call, so it **overstates** the storage delta and is a proxy for recorded
ledger state, not the on-chain entry size.

### (b) `failed_attestations_consume_slots_and_a_full_list_blocks_the_next_attester`

Pins the slot-consumption rule on one pair (`0xC1…` hash), using
`#[should_panic(expected = "attestation list full")]` so the exact error string
is part of the test:

1. `a1` attests `pass=false` → returns `0` (consumes slot 1, counts nowhere);
2. `a2` attests `pass=false` → returns `0` (slot 2);
3. `a3` attests `pass=true` → returns `1` (slot 3; the list is now full);
4. `receipt_count == 3` and `upgrade_allowed(..., min_quorum=2)` is `false`:
   **two permanent failures make the pair un-quotable forever** — there is no
   retraction, replacement or overwrite path (lib.rs `attest` lines 279-299);
5. an e4-style rotation (`propose_rotation` → `approve_rotation` → wait
   `DELAY` → `apply_rotation`) seats a newcomer in place of `a3`; the newcomer's
   `attest` then panics with exactly **`attestation list full`** — the string at
   [contracts/registry-timelock/src/lib.rs](../../contracts/registry-timelock/src/lib.rs)
   line 282 (`assert!(list.len() < MAX_ATTESTERS, "attestation list full")`),
   matching the live testnet observation in
   [../verification/e4-attester-rotation-proof.md](../verification/e4-attester-rotation-proof.md)
   section 6. Only a rebuild (a new wasm hash) resets a full list.

Arithmetic note (the task brief's literal scenario): with `MAX_ATTESTERS = 3`
the **third** attester still fits (the list reaches 3); the error hits the
**fourth** distinct allowlisted attester, which is why the test rotates a
newcomer in before expecting the panic. The test pins the real shipped
behavior, not the idealized one.

New snapshot file:
`contracts/registry-timelock/test_snapshots/test/failed_attestations_consume_slots_and_a_full_list_blocks_the_next_attester.1.json`
(18,586 bytes). No existing snapshot file changed (`git status` shows only the
two new files plus the test source).

### (c) Storage-size delta — what was and was not measured

soroban-sdk 29.0.1 exposes **no per-entry byte-count API** to a test
(`Storage`/`Persistent`/`Instance` have `get`/`set`/`update`/`extend_ttl`/
`remove` and TTL getters, but no size getter), so no in-test byte delta exists.
The measured artifacts are the snapshot key counts and sizes above; the
per-entry cost model in section 3 is an **estimate**, not a measurement.

## 3. Storage model (exact types from lib.rs) and per-entry cost estimate

Shipped layout, [contracts/registry-timelock/src/lib.rs](../../contracts/registry-timelock/src/lib.rs):

| Item | Exact declaration | Lines |
| --- | --- | --- |
| Receipt map key | `DataKey::Receipts` — value type `Map<(Address, BytesN<32>), Vec<Receipt>>` (doc comment says `Map<(contract_id, wasm_hash), Vec<Receipt>>`) | 41-42 |
| Map init | constructor stores an empty `Map::<(Address, BytesN<32>), Vec<Receipt>>::new(&env)` in **instance** storage | 93-96 |
| Receipt value | `struct Receipt { attester: Address, pass: bool, tool_version: String, ledger: u32 }` | 49-56 |
| Per-pair cap | `const MAX_ATTESTERS: u32 = 3;` checked by `assert!(list.len() < MAX_ATTESTERS, "attestation list full")` **before** recording, regardless of `pass` | 61, 282 |
| Write path | `attest` reads the whole map, mutates one pair's `Vec`, then `env.storage().instance().set(&DataKey::Receipts, &receipts)` — whole-map rewrite per call | 279-296 |
| Read paths | `passing_count`, `upgrade_allowed` iterate the pair's list; `receipt_count` returns its length (history; includes rotated-out attesters); no function deletes or archives anything | 304-369 |

Cost model (**estimate** — XDR wire shape per
[stellar-xdr](https://crates.io/crates/stellar-xdr) definitions; `ScAddress` is
a union of 4-byte discriminant + `AccountId`/`ContractId` ≈ 4 + 4 + 32 bytes;
host-side entry accounting and rent are **not** modeled and were not verified):

| Component | Encoding | Estimate |
| --- | --- | ---: |
| `Address` (account or contract) | `ScAddress` union: 4 (discriminant) + 4 (inner id type) + 32 (ed25519/contract hash) | ≈ 40 B |
| `BytesN<32>` (wasm hash) | XDR `bytes<4>`: 4 length + 32 payload | ≈ 36 B |
| `bool` (`pass`) | XDR boolean | 4 B |
| `String` (`tool_version`, e.g. `"v0.1.0"`) | 4 length + 6 bytes (+2 padding) | ≈ 12 B |
| `u32` (`ledger`) | XDR uint | 4 B |
| **One `Receipt`** | sum of the above | **≈ 60 B** |
| Map key per pair `(Address, BytesN<32>)` | 2-element vec: 4 + 40 + 36 | ≈ 80 B |
| Pair list header | `Vec` length prefix | 4 B |
| **Marginal cost per new attested pair** | key + list header (+ its receipts) | **≈ 84 B + ≈ 60 B/receipt** |

So the receipts structure alone is roughly `84 B × pairs + 60 B × receipts`:
the 20-pair test's map is on the order of ~2.9 KB of XDR; 1,000 attested pairs
with one receipt each would be on the order of ~144 KB — against a per-ledger-entry
size cap that is protocol-dependent and **was not verified here** (historically
on the order of tens of KiB in Soroban). Treat these as order-of-magnitude
concerns, not measured limits. Two structural consequences matter more than the
absolute bytes:

1. **One entry, one cap.** The entire history for every pair shares a single
   instance-storage entry, so it hits the entry-size limit (whatever it is) as
   one unit; there is no per-pair isolation.
2. **Write amplification.** Every `attest` rewrites the whole map, so the fee
   and CPU cost of one attestation grows linearly with the total number of
   distinct pairs ever attested — a liveness/cost spiral independent of the
   entry cap (threat 5).

## 4. Soroban instance-storage / rent caveat (explicitly not verified on-chain)

- The map lives in the contract's **instance storage** entry, which lives as long
  as the contract and is billed as persistent storage. Per-key entries in
  Soroban are billed via rent-style fees that depend on **entry size** and
  **time-to-live**; ledger entries also have a **maximum size**; TTL bounds
  (`min_persistent_entry_ttl`, `max_entry_ttl` in network ledger info — visible
  in soroban-sdk 29.0.1's `LedgerInfo`, not asserted here) come from the network,
  not from this repo.
- **Exact current rent limits, fee figures and the entry-size cap were NOT
  verified on-chain for this repo.** Nothing in this document measures rent. The
  threat model states the same caveat
  ([../threat-model.md](../threat-model.md) gap 7: "exact current limits were
  **not verified** here").
- Consequence if a limit is hit: `attest` reverts, so **new** wasm hashes can
  never form a quorum and the upgrade gate is bricked for them (liveness, threat
  5). Hashes that already reached quorum keep working because the guarded
  contract only reads, never writes, the map.

## 5. Migration note — per-key `persistent()` storage with TTL/archival

Planned target design:
[../design/v5-registry-hardening.md](../design/v5-registry-hardening.md)
("registry v3 hardening (G5)"; its D2 failed-receipt replacement and D4 receipt
getters are designed to land together with this storage change, and it links
back to this note). **PLANNED — no code in the shipped wasm.**

What changes:

- **Layout:** the single `DataKey::Receipts` `Map` entry becomes **one entry per
  pair**, e.g. a `DataKey::Receipts(Address, BytesN<32>)`-style key written
  through `env.storage().persistent()`. The soroban-sdk 29.0.1 `Persistent`
  surface needed is `get` / `set` / `update` / `try_update` / `extend_ttl` /
  `extend_ttl_with_limits` / `remove` (verified against the local SDK source).
- **Write amplification:** `attest` touches only the pair's entry (read →
  append → write → extend TTL), making per-attestation cost O(1) in the number
  of distinct pairs.
- **TTL / archival:** each pair entry carries a TTL (extended on each attest);
  cold pairs **expire** instead of accumulating forever, bounding total state;
  `remove` gives the explicit archive/delete path that neither registry has
  today. Pairs that expire lose history — a policy decision the v5 doc must
  make explicit (the gate itself only needs the current pair's list).
- **Read paths:** `receipt_count` / `passing_count` / `upgrade_allowed` read one
  entry instead of deserializing the whole map.
- **Trade-off:** every *active* pair now pays its own per-entry overhead and
  rent instead of sharing one entry; the giant-entry cap risk is replaced by
  per-entry TTL management.

**Redeploy required: yes.**

- A storage-layout change cannot be reshaped in place: a **new contract version**
  is required, and the v5 compatibility matrix specifies a **fresh deployment
  with no on-chain state carry-over**. Preserving existing receipts would need a
  one-shot migration (off-chain copy or a migration entrypoint) — not designed
  in this note.
- `guard scan`'s `storage-key-drift` rule will flag the `DataKey` change between
  baseline and candidate — that is the intended visibility, not a blocker
  (see [../design/v3-project-policy.md](../design/v3-project-policy.md) and
  [../FEATURE-GUIDE.md](../FEATURE-GUIDE.md)).
- The guarded contract's registry call surface (`upgrade_allowed` signature) is
  unchanged, but the guarded contract stores its **registry address** at
  construction, so a guarded deployment must be re-pointed at the new registry
  (redeploy) — the v1-compatible gate interface does not survive a new registry
  *instance* for free.

## 6. What is not claimed

- No rent, fee or entry-size measurement on testnet or mainnet; no load test to
  any limit; no on-chain verification of anything in sections 3-4.
- The byte figures are XDR wire-shape estimates, not host-side accounting, and
  exclude ledger-entry wrapper overhead.
- The migration is a design note; the v5 changes are PLANNED roadmap items
  ([ROADMAP.md](../../ROADMAP.md) G12: storage tests land here; fee/rent
  measurement and the migration itself remain open).
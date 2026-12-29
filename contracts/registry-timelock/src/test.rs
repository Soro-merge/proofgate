#![cfg(test)]

use super::*;
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, BytesN, Env, String,
};

const DELAY: u32 = 30;

struct Setup {
    env: Env,
    admin: Address,
    a1: Address,
    a2: Address,
    a3: Address,
    target: Address,
    client: RegistryClient<'static>,
}

fn setup() -> Setup {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let a1 = Address::generate(&env);
    let a2 = Address::generate(&env);
    let a3 = Address::generate(&env);
    let target = Address::generate(&env);
    let id = env.register(Registry, (&admin, &a1, &a2, &a3, &DELAY));
    let client = RegistryClient::new(&env, &id);
    Setup {
        env,
        admin,
        a1,
        a2,
        a3,
        target,
        client,
    }
}

fn attest_pass(s: &Setup, attester: &Address, hash: &BytesN<32>) -> u32 {
    let tool = String::from_str(&s.env, "v0.1.0");
    s.client
        .attest(attester, &s.target, hash, &true, &tool, &s.admin)
}

// --- constructor invariants -------------------------------------------------

#[test]
#[should_panic]
fn constructor_rejects_duplicate_attesters() {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let a1 = Address::generate(&env);
    let a3 = Address::generate(&env);
    env.register(Registry, (&admin, &a1, &a1, &a3, &DELAY));
}

#[test]
#[should_panic]
fn constructor_rejects_admin_as_attester() {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let a2 = Address::generate(&env);
    let a3 = Address::generate(&env);
    env.register(Registry, (&admin, &admin, &a2, &a3, &DELAY));
}

#[test]
#[should_panic]
fn constructor_rejects_zero_rotation_delay() {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let a1 = Address::generate(&env);
    let a2 = Address::generate(&env);
    let a3 = Address::generate(&env);
    env.register(Registry, (&admin, &a1, &a2, &a3, &0u32));
}

// --- v1-compatible gate behavior before any rotation -------------------------

#[test]
fn gate_behaves_like_v1_before_rotation() {
    let s = setup();
    let hash = BytesN::from_array(&s.env, &[7u8; 32]);

    let (allowed0, _) = s.client.upgrade_allowed(&s.target, &hash, &s.admin, &2);
    assert!(!allowed0);

    assert_eq!(attest_pass(&s, &s.a1, &hash), 1);
    let (allowed1, _) = s.client.upgrade_allowed(&s.target, &hash, &s.admin, &2);
    assert!(!allowed1, "one attestation is below quorum");

    assert_eq!(attest_pass(&s, &s.a2, &hash), 2);
    let (allowed2, _quorum_ledger) = s.client.upgrade_allowed(&s.target, &hash, &s.admin, &2);
    assert!(allowed2);
    assert_eq!(s.client.passing_count(&s.target, &hash, &s.admin), 2);
    assert_eq!(s.client.receipt_count(&s.target, &hash), 2);

    let atts = s.client.attesters();
    assert_eq!(atts.len(), 3);
    assert_eq!(s.client.rotation_delay(), DELAY);
    assert!(s.client.pending_rotation().is_none());
}

#[test]
#[should_panic]
fn admin_cannot_attest_its_own_upgrade() {
    let s = setup();
    let hash = BytesN::from_array(&s.env, &[9u8; 32]);
    attest_pass(&s, &s.admin, &hash);
}

#[test]
#[should_panic]
fn non_allowlisted_key_cannot_attest() {
    let s = setup();
    let outsider = Address::generate(&s.env);
    let hash = BytesN::from_array(&s.env, &[3u8; 32]);
    attest_pass(&s, &outsider, &hash);
}

// --- rotation authorization ---------------------------------------------------

#[test]
#[should_panic]
fn non_allowlisted_key_cannot_propose() {
    let s = setup();
    let outsider = Address::generate(&s.env);
    let n3 = Address::generate(&s.env);
    s.client
        .propose_rotation(&outsider, &s.a1, &s.a2, &n3, &s.admin);
}

#[test]
#[should_panic]
fn admin_cannot_propose_rotation() {
    let s = setup();
    let n3 = Address::generate(&s.env);
    s.client
        .propose_rotation(&s.admin, &s.a1, &s.a2, &n3, &s.admin);
}

#[test]
#[should_panic]
fn non_allowlisted_key_cannot_approve() {
    let s = setup();
    let outsider = Address::generate(&s.env);
    let n3 = Address::generate(&s.env);
    s.client
        .propose_rotation(&s.a1, &s.a1, &s.a2, &n3, &s.admin);
    s.client.approve_rotation(&outsider, &s.admin);
}

#[test]
#[should_panic]
fn non_allowlisted_key_cannot_apply() {
    let s = setup();
    let outsider = Address::generate(&s.env);
    let n3 = Address::generate(&s.env);
    s.client
        .propose_rotation(&s.a1, &s.a1, &s.a2, &n3, &s.admin);
    s.client.approve_rotation(&s.a2, &s.admin);
    s.env.ledger().with_mut(|l| l.sequence_number += DELAY);
    s.client.apply_rotation(&outsider, &s.admin);
}

#[test]
#[should_panic]
fn propose_rejects_duplicate_new_addresses() {
    let s = setup();
    s.client
        .propose_rotation(&s.a1, &s.a1, &s.a2, &s.a2, &s.admin);
}

#[test]
#[should_panic]
fn propose_rejects_admin_as_new_attester() {
    let s = setup();
    s.client
        .propose_rotation(&s.a1, &s.a1, &s.a2, &s.admin, &s.admin);
}

// --- timelock and approval counting -------------------------------------------

#[test]
#[should_panic]
fn apply_before_delay_is_rejected() {
    let s = setup();
    let n3 = Address::generate(&s.env);
    s.client
        .propose_rotation(&s.a1, &s.a1, &s.a2, &n3, &s.admin);
    s.client.approve_rotation(&s.a2, &s.admin);
    // advance less than the full delay
    s.env.ledger().with_mut(|l| l.sequence_number += DELAY - 1);
    s.client.apply_rotation(&s.a1, &s.admin);
}

#[test]
#[should_panic]
fn apply_with_single_approval_is_rejected() {
    let s = setup();
    let n3 = Address::generate(&s.env);
    s.client
        .propose_rotation(&s.a1, &s.a1, &s.a2, &n3, &s.admin);
    s.env.ledger().with_mut(|l| l.sequence_number += DELAY);
    s.client.apply_rotation(&s.a1, &s.admin);
}

#[test]
#[should_panic]
fn duplicate_approval_by_same_attester_is_rejected() {
    let s = setup();
    let n3 = Address::generate(&s.env);
    s.client
        .propose_rotation(&s.a1, &s.a1, &s.a2, &n3, &s.admin);
    s.client.approve_rotation(&s.a2, &s.admin);
    s.client.approve_rotation(&s.a2, &s.admin);
}

#[test]
#[should_panic]
fn re_proposal_resets_approvals() {
    let s = setup();
    let n3 = Address::generate(&s.env);
    let n3b = Address::generate(&s.env);
    s.client
        .propose_rotation(&s.a1, &s.a1, &s.a2, &n3, &s.admin);
    s.client.approve_rotation(&s.a2, &s.admin);
    // a fresh proposal replaces the old one and resets approvals
    s.client
        .propose_rotation(&s.a1, &s.a1, &s.a2, &n3b, &s.admin);
    s.env.ledger().with_mut(|l| l.sequence_number += DELAY);
    s.client.apply_rotation(&s.a1, &s.admin);
}

#[test]
#[should_panic]
fn approve_without_pending_rotation_is_rejected() {
    let s = setup();
    s.client.approve_rotation(&s.a1, &s.admin);
}

// --- happy path: rotation changes the allowlist and the quorum -----------------

#[test]
fn rotation_after_delay_rotates_allowlist_and_drops_removed_receipts() {
    let s = setup();
    let newcomer = Address::generate(&s.env);
    let hash = BytesN::from_array(&s.env, &[5u8; 32]);

    // Three passing receipts, one from each current attester.
    assert_eq!(attest_pass(&s, &s.a1, &hash), 1);
    assert_eq!(attest_pass(&s, &s.a2, &hash), 2);
    assert_eq!(attest_pass(&s, &s.a3, &hash), 3);
    let (allowed, _) = s.client.upgrade_allowed(&s.target, &hash, &s.admin, &3);
    assert!(allowed, "3-of-3 quorum before rotation");

    // Propose keeping a1 and a2, replacing a3 with a newcomer.
    let req = s
        .client
        .propose_rotation(&s.a1, &s.a1, &s.a2, &newcomer, &s.admin);
    assert_eq!(req.approvals.len(), 1);
    assert_eq!(s.client.approve_rotation(&s.a2, &s.admin), 2);

    let pending = s.client.pending_rotation().expect("pending rotation");
    assert_eq!(pending.new_a3, newcomer);
    assert_eq!(pending.approvals.len(), 2);

    // After the delay the rotation applies.
    s.env.ledger().with_mut(|l| l.sequence_number += DELAY);
    s.client.apply_rotation(&s.a1, &s.admin);

    let atts = s.client.attesters();
    assert_eq!(atts.len(), 3);
    assert_eq!(atts.get(0).unwrap(), s.a1);
    assert_eq!(atts.get(1).unwrap(), s.a2);
    assert_eq!(atts.get(2).unwrap(), newcomer);
    assert!(s.client.pending_rotation().is_none());

    // T5: the rotated-out attester's receipt no longer counts toward quorum.
    assert_eq!(s.client.passing_count(&s.target, &hash, &s.admin), 2);
    assert_eq!(s.client.receipt_count(&s.target, &hash), 3);
    let (allowed3, _) = s.client.upgrade_allowed(&s.target, &hash, &s.admin, &3);
    assert!(!allowed3, "old 3-of-3 quorum must not survive the rotation");
    let (allowed2, _) = s.client.upgrade_allowed(&s.target, &hash, &s.admin, &2);
    assert!(allowed2, "the two surviving attesters still reach 2-of-3");
}

#[test]
#[should_panic]
fn removed_attester_cannot_attest_after_rotation() {
    let s = setup();
    let newcomer = Address::generate(&s.env);
    s.client
        .propose_rotation(&s.a1, &s.a1, &s.a2, &newcomer, &s.admin);
    s.client.approve_rotation(&s.a2, &s.admin);
    s.env.ledger().with_mut(|l| l.sequence_number += DELAY);
    s.client.apply_rotation(&s.a1, &s.admin);

    let hash = BytesN::from_array(&s.env, &[6u8; 32]);
    attest_pass(&s, &s.a3, &hash);
}

#[test]
fn new_attester_can_attest_after_rotation() {
    let s = setup();
    let newcomer = Address::generate(&s.env);
    s.client
        .propose_rotation(&s.a1, &s.a1, &s.a2, &newcomer, &s.admin);
    s.client.approve_rotation(&s.a2, &s.admin);
    s.env.ledger().with_mut(|l| l.sequence_number += DELAY);
    s.client.apply_rotation(&s.a1, &s.admin);

    let hash = BytesN::from_array(&s.env, &[6u8; 32]);
    assert_eq!(attest_pass(&s, &newcomer, &hash), 1);
}

#[test]
#[should_panic]
fn lying_admin_id_can_only_fail_apply_never_seat_the_admin() {
    let s = setup();
    let n3 = Address::generate(&s.env);
    s.client
        .propose_rotation(&s.a1, &s.a1, &s.a2, &n3, &s.admin);
    s.client.approve_rotation(&s.a2, &s.admin);
    s.env.ledger().with_mut(|l| l.sequence_number += DELAY);
    // Claiming admin == a1 (a lie) makes the new set contain the claimed admin,
    // so apply fails. A caller-supplied admin_id can therefore only break its
    // own apply; seating the real admin requires passing the real admin_id,
    // which the new-set validation rejects.
    s.client.apply_rotation(&s.a1, &s.a1);
}

// --- G12 storage-growth characterization (pins current behavior; no change) ---
//
// These tests document the receipt-map growth model analysed in
// docs/research/registry-storage-growth.md: receipts live in one
// instance-storage Map<(Address, BytesN<32>), Vec<Receipt>> that is never
// pruned, and a failed attestation consumes a receipt slot exactly like a
// passing one. They must keep passing until a v5 registry intentionally
// changes this behavior.

/// (a) The receipts Map grows unboundedly with distinct pairs: every
/// `(contract_id, wasm_hash)` pair gets its own key in the single
/// instance-storage entry, nothing is pruned, and many pairs coexist
/// (threat-model section 3 gap 7 / threat 5). 20 distinct pairs are
/// attested here; each keeps exactly its own receipt after later attestations
/// rewrite the whole map.
#[test]
fn receipts_grow_unboundedly_with_distinct_pairs() {
    let s = setup();
    // 20 distinct pairs: 4 guarded-contract ids x 5 wasm hashes.
    let contract_ids: [Address; 4] = core::array::from_fn(|_| Address::generate(&s.env));
    let hashes: [BytesN<32>; 5] = core::array::from_fn(|h| {
        let mut arr = [0u8; 32];
        arr[0] = 0xA1;
        arr[1] = h as u8;
        BytesN::from_array(&s.env, &arr)
    });

    let mut attestations = 0u32;
    for cid in contract_ids.iter() {
        for hash in hashes.iter() {
            let tool = String::from_str(&s.env, "v0.1.0");
            let passing = s.client.attest(&s.a1, cid, hash, &true, &tool, &s.admin);
            assert_eq!(passing, 1, "a fresh pair starts with one passing receipt");
            assert_eq!(s.client.receipt_count(cid, hash), 1);
            attestations += 1;
        }
    }
    assert_eq!(attestations, 20);

    // All 20 pairs coexist in the same Map entry: each still holds exactly its
    // own single receipt after the later attestations rewrote the whole map,
    // and an unrelated pair is still empty.
    for cid in &contract_ids {
        for hash in &hashes {
            assert_eq!(s.client.receipt_count(cid, hash), 1, "pair must coexist");
        }
    }
    let fresh = BytesN::from_array(&s.env, &[0xFF; 32]);
    assert_eq!(s.client.receipt_count(&s.target, &fresh), 0);
}

/// (b) A failed attestation (`pass=false`) consumes one of the three receipt
/// slots exactly like a passing one: `attest` checks `list.len() <
/// MAX_ATTESTERS` before recording, regardless of `pass` (lib.rs line 282).
/// Two failures therefore make the pair permanently un-quotable, and once all
/// three slots are used the `"attestation list full"` error blocks any further
/// distinct attester -- including one rotated in later (threat-model gaps 5
/// and 6; e4 proof section 6).
///
/// Note: with `MAX_ATTESTERS = 3` the *third* attester still fits (the list
/// reaches 3); the error hits the *fourth* distinct allowlisted attester,
/// which is why this test rotates a newcomer in before expecting
/// `"attestation list full"`. Only a rebuild (a new wasm hash) resets it.
#[test]
#[should_panic(expected = "attestation list full")]
fn failed_attestations_consume_slots_and_a_full_list_blocks_the_next_attester() {
    let s = setup();
    let hash = BytesN::from_array(&s.env, &[0xC1; 32]);
    let tool = String::from_str(&s.env, "v0.1.0");

    // Two failing receipts consume slots 1-2 and never count toward a quorum.
    assert_eq!(
        s.client
            .attest(&s.a1, &s.target, &hash, &false, &tool, &s.admin),
        0
    );
    assert_eq!(
        s.client
            .attest(&s.a2, &s.target, &hash, &false, &tool, &s.admin),
        0
    );
    // The third (last) slot: one passing receipt cannot reach the 2-of-3
    // quorum, and neither failure can be retracted or replaced.
    assert_eq!(
        s.client
            .attest(&s.a3, &s.target, &hash, &true, &tool, &s.admin),
        1
    );
    assert_eq!(
        s.client.receipt_count(&s.target, &hash),
        3,
        "all three slots consumed"
    );
    let (allowed, _) = s.client.upgrade_allowed(&s.target, &hash, &s.admin, &2);
    assert!(!allowed, "two permanent failures block the 2-of-3 quorum");

    // Rotate a3 out for a newcomer (the e4 flow). The pair's list is full, so
    // the new allowlisted attester is refused with "attestation list full".
    let newcomer = Address::generate(&s.env);
    s.client
        .propose_rotation(&s.a1, &s.a1, &s.a2, &newcomer, &s.admin);
    s.client.approve_rotation(&s.a2, &s.admin);
    s.env.ledger().with_mut(|l| l.sequence_number += DELAY);
    s.client.apply_rotation(&s.a1, &s.admin);
    s.client
        .attest(&newcomer, &s.target, &hash, &true, &tool, &s.admin);
    // ^ panics: "attestation list full"
}

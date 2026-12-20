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

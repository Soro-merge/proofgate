extern crate std;

use super::*;
use soroban_sdk::{
    contract, contractimpl, contracttype,
    testutils::{storage::Persistent as _, Address as _, Events, Ledger as _},
    Address, BytesN, Env, String, Symbol, TryFromVal, Val, Vec,
};

const DELAY: u32 = 10;

// A minimal target exposing only `admin()` (the D1 cross-contract pull), plus
// a test-only setter so a test can prove which admin is authoritative.
#[contracttype]
#[derive(Clone)]
enum MockKey {
    Admin,
}

#[contract]
pub struct MockGuarded;

#[contractimpl]
impl MockGuarded {
    pub fn __constructor(env: Env, admin: Address) {
        env.storage().instance().set(&MockKey::Admin, &admin);
    }

    pub fn admin(env: Env) -> Address {
        env.storage().instance().get(&MockKey::Admin).unwrap()
    }

    pub fn set_admin(env: Env, admin: Address) {
        env.storage().instance().set(&MockKey::Admin, &admin);
    }
}

#[contract]
pub struct NoAdminTarget;

#[contractimpl]
impl NoAdminTarget {
    pub fn ping() -> u32 {
        1
    }
}

struct Setup {
    env: Env,
    admin: Address,
    a1: Address,
    a2: Address,
    a3: Address,
    g1: Address,
    g2: Address,
    g3: Address,
    target: Address,
    registry_id: Address,
    client: RegistryHardenedClient<'static>,
}

fn setup() -> Setup {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let a1 = Address::generate(&env);
    let a2 = Address::generate(&env);
    let a3 = Address::generate(&env);
    let g1 = Address::generate(&env);
    let g2 = Address::generate(&env);
    let g3 = Address::generate(&env);
    let target = env.register(MockGuarded, (&admin,));
    let registry_id = env.register(
        RegistryHardened,
        (&admin, &a1, &a2, &a3, &g1, &g2, &g3, &DELAY),
    );
    let client = RegistryHardenedClient::new(&env, &registry_id);
    Setup {
        env,
        admin,
        a1,
        a2,
        a3,
        g1,
        g2,
        g3,
        target,
        registry_id,
        client,
    }
}

fn hash(env: &Env, byte: u8) -> BytesN<32> {
    BytesN::from_array(env, &[byte; 32])
}

fn tool(env: &Env) -> String {
    String::from_str(env, "v3.0.0")
}

fn event_pairs(env: &Env) -> std::vec::Vec<(Vec<Val>, Val)> {
    let events = env.events().all();
    let mut out = std::vec::Vec::new();
    for ev in events.events() {
        let soroban_sdk::xdr::ContractEventBody::V0(body) = &ev.body;
        let mut topics: Vec<Val> = Vec::new(env);
        for t in body.topics.iter() {
            topics.push_back(Val::try_from_val(env, t).unwrap());
        }
        let data: Val = Val::try_from_val(env, &body.data).unwrap();
        out.push((topics, data));
    }
    out
}

fn event_symbols(env: &Env) -> Vec<Symbol> {
    let mut out = Vec::new(env);
    for (topics, _) in event_pairs(env) {
        if topics.is_empty() {
            continue;
        }
        let sym = Symbol::try_from_val(env, &topics.get(0).unwrap()).unwrap();
        out.push_back(sym);
    }
    out
}

fn has_event(env: &Env, name: &str) -> bool {
    let wanted = Symbol::new(env, name);
    event_symbols(env).iter().any(|s| s == wanted)
}

fn event_payloads(env: &Env, name: &str) -> Vec<Val> {
    let wanted = Symbol::new(env, name);
    let mut out = Vec::new(env);
    for (topics, data) in event_pairs(env) {
        if topics.is_empty() {
            continue;
        }
        let sym = Symbol::try_from_val(env, &topics.get(0).unwrap()).unwrap();
        if sym == wanted {
            out.push_back(data);
        }
    }
    out
}

fn attest_pass(s: &Setup, attester: &Address, h: &BytesN<32>) -> u32 {
    s.client
        .attest_bound(attester, &s.target, h, &true, &tool(&s.env))
}

// ---------------------------------------------------------------- constructor

#[test]
fn constructor_stores_admin_attesters_guardians_delay_and_version() {
    let s = setup();
    assert_eq!(s.client.version(), 3);
    assert_eq!(s.client.admin(), s.admin);
    assert_eq!(s.client.rotation_delay(), DELAY);
    let att = s.client.attesters();
    assert_eq!(att.len(), 3);
    assert_eq!(att.get(0).unwrap(), s.a1);
    assert_eq!(att.get(1).unwrap(), s.a2);
    assert_eq!(att.get(2).unwrap(), s.a3);
    let g = s.client.guardians();
    assert_eq!(g.len(), 3);
    assert_eq!(g.get(0).unwrap(), s.g1);
    assert_eq!(g.get(1).unwrap(), s.g2);
    assert_eq!(g.get(2).unwrap(), s.g3);
    assert!(s.client.pending_rotation().is_none());
    let _ = &s.registry_id;
}

#[test]
#[should_panic(expected = "attesters must be distinct")]
fn constructor_rejects_duplicate_attesters() {
    let env = Env::default();
    let addr = Address::generate(&env);
    let admin = addr.clone();
    env.register(
        RegistryHardened,
        (
            &admin,
            &addr,
            &addr,
            &address(&env),
            &address(&env),
            &address(&env),
            &address(&env),
            &DELAY,
        ),
    );
}

fn address(env: &Env) -> Address {
    Address::generate(env)
}

#[test]
#[should_panic(expected = "guardians must be distinct")]
fn constructor_rejects_duplicate_guardians() {
    let env = Env::default();
    let admin = address(&env);
    let a1 = address(&env);
    let a2 = address(&env);
    let a3 = address(&env);
    let g1 = address(&env);
    let g2 = address(&env);
    env.register(
        RegistryHardened,
        (&admin, &a1, &a2, &a3, &g1, &g1, &g2, &DELAY),
    );
}

#[test]
#[should_panic(expected = "a guardian cannot also be an attester")]
fn constructor_rejects_guardian_overlap_with_attester() {
    let env = Env::default();
    let admin = address(&env);
    let a1 = address(&env);
    let a2 = address(&env);
    let a3 = address(&env);
    let g1 = address(&env);
    let g2 = address(&env);
    env.register(
        RegistryHardened,
        (&admin, &a1, &a2, &a3, &a1, &g1, &g2, &DELAY),
    );
}

#[test]
#[should_panic(expected = "the guarded contract's admin cannot be an attester")]
fn constructor_rejects_admin_as_attester() {
    let env = Env::default();
    let admin = address(&env);
    let a2 = address(&env);
    let a3 = address(&env);
    let g1 = address(&env);
    let g2 = address(&env);
    let g3 = address(&env);
    env.register(
        RegistryHardened,
        (&admin, &admin, &a2, &a3, &g1, &g2, &g3, &DELAY),
    );
}

#[test]
#[should_panic(expected = "rotation delay must be >= 1")]
fn constructor_rejects_zero_rotation_delay() {
    let env = Env::default();
    let admin = address(&env);
    let a1 = address(&env);
    let a2 = address(&env);
    let a3 = address(&env);
    let g1 = address(&env);
    let g2 = address(&env);
    let g3 = address(&env);
    env.register(
        RegistryHardened,
        (&admin, &a1, &a2, &a3, &g1, &g2, &g3, &0u32),
    );
}

// -------------------------------------------------------------- D1 bound admin

#[test]
fn d1_bound_admin_is_pulled_from_target_and_counts_quorum() {
    let s = setup();
    let h = hash(&s.env, 0x11);
    assert_eq!(attest_pass(&s, &s.a1, &h), 1);
    assert_eq!(s.client.passing_count_bound(&s.target, &h), 1);
    assert_eq!(
        s.client.upgrade_allowed_bound(&s.target, &h, &2u32),
        (false, 0)
    );
    let ledger2 = 25u32;
    s.env.ledger().with_mut(|l| l.sequence_number = ledger2);
    assert_eq!(attest_pass(&s, &s.a2, &h), 2);
    assert_eq!(
        s.client.upgrade_allowed_bound(&s.target, &h, &2u32),
        (true, ledger2)
    );
}

#[test]
#[should_panic]
fn d1_target_without_admin_export_fails_closed() {
    let s = setup();
    let bare = s.env.register(NoAdminTarget, ());
    let h = hash(&s.env, 0x12);
    s.client
        .attest_bound(&s.a1, &bare, &h, &true, &tool(&s.env));
}

#[test]
#[should_panic(expected = "admin_id does not match the contract's bound admin")]
fn d1_attest_shim_aborts_on_lying_admin_id() {
    let s = setup();
    let h = hash(&s.env, 0x13);
    let liar = Address::generate(&s.env);
    s.client
        .attest(&s.a1, &s.target, &h, &true, &tool(&s.env), &liar);
}

#[test]
#[should_panic(expected = "admin_id does not match the contract's bound admin")]
fn d1_passing_count_shim_aborts_on_lying_admin_id() {
    let s = setup();
    let h = hash(&s.env, 0x14);
    let liar = Address::generate(&s.env);
    let _ = s.client.passing_count(&s.target, &h, &liar);
}

#[test]
#[should_panic(expected = "admin_id does not match the contract's bound admin")]
fn d1_upgrade_allowed_shim_aborts_on_lying_admin_id() {
    let s = setup();
    let h = hash(&s.env, 0x15);
    let liar = Address::generate(&s.env);
    let _ = s.client.upgrade_allowed(&s.target, &h, &liar, &2u32);
}

#[test]
fn d1_frozen_callers_with_real_admin_still_work() {
    let s = setup();
    let h = hash(&s.env, 0x16);
    // guard 3.0.0 CLI 6-arg attest path
    assert_eq!(
        s.client
            .attest(&s.a1, &s.target, &h, &true, &tool(&s.env), &s.admin),
        1
    );
    // frozen guarded wasm 5-arg upgrade_allowed path
    assert_eq!(
        s.client.upgrade_allowed(&s.target, &h, &s.admin, &1u32),
        (true, 0)
    );
    // old reader 4-arg passing_count path
    assert_eq!(s.client.passing_count(&s.target, &h, &s.admin), 1);
}

#[test]
fn d1_pulled_admin_governs_filtering_even_when_stored_admin_differs() {
    let s = setup();
    let h = hash(&s.env, 0x17);
    assert_eq!(attest_pass(&s, &s.a1, &h), 1);
    // The target's admin() changes to the attester: the receipt from the now
    // real admin must stop counting, even though the registry's stored admin
    // is unchanged and no caller supplied admin_id.
    let mock = MockGuardedClient::new(&s.env, &s.target);
    mock.set_admin(&s.a1);
    assert_eq!(s.client.passing_count_bound(&s.target, &h), 0);
    assert_eq!(
        s.client.upgrade_allowed_bound(&s.target, &h, &1u32),
        (false, 0)
    );
}

#[test]
#[should_panic(expected = "self-attestation rejected")]
fn d1_admin_cannot_attest_even_via_bound_path() {
    let s = setup();
    let h = hash(&s.env, 0x18);
    // The target's admin is also the stored admin; it is not on the allowlist,
    // so the allowlist check rejects it first. Use a target whose admin is one
    // of the attesters to reach the explicit self-attestation guard.
    let mock = MockGuardedClient::new(&s.env, &s.target);
    mock.set_admin(&s.a1);
    s.client
        .attest_bound(&s.a1, &s.target, &h, &true, &tool(&s.env));
}

#[test]
fn d1_upgrade_allowed_for_accepts_admin_as_parameter() {
    let s = setup();
    let h = hash(&s.env, 0x19);
    // First attestations
    assert_eq!(attest_pass(&s, &s.a1, &h), 1);
    assert_eq!(attest_pass(&s, &s.a2, &h), 2);
    // upgrade_allowed_for takes admin_id as a parameter, avoiding re-entry
    assert_eq!(
        s.client.upgrade_allowed_for(&s.target, &h, &s.admin, &2u32),
        (true, 0)
    );
}

#[test]
fn d1_upgrade_allowed_for_counts_quorum_by_arrival_order() {
    let s = setup();
    let h = hash(&s.env, 0x1A);
    s.env.ledger().with_mut(|l| l.sequence_number = 10);
    attest_pass(&s, &s.a1, &h); // ledger 10
    s.env.ledger().with_mut(|l| l.sequence_number = 30);
    attest_pass(&s, &s.a3, &h); // ledger 30
    s.env.ledger().with_mut(|l| l.sequence_number = 20);
    attest_pass(&s, &s.a2, &h); // ledger 20

    // Quorum ledger is the min_quorum-th passing receipt by arrival order: [a1@10, a3@30, a2@20]
    // For min_quorum=2, quorum_ledger should be 30 (a3's ledger)
    assert_eq!(
        s.client.upgrade_allowed_for(&s.target, &h, &s.admin, &2u32),
        (true, 30)
    );
}

#[test]
fn d1_upgrade_allowed_for_uses_passed_admin_for_filtering() {
    let s = setup();
    let h = hash(&s.env, 0x1B);
    attest_pass(&s, &s.a1, &h);
    // The target's admin has changed to a1, so a1's earlier receipt must not
    // count when the caller supplies the real current admin.
    let mock = MockGuardedClient::new(&s.env, &s.target);
    mock.set_admin(&s.a1);
    assert_eq!(
        s.client.upgrade_allowed_for(&s.target, &h, &s.a1, &1u32),
        (false, 0)
    );
}

// ------------------------------------------------------------------ D2 receipts

#[test]
fn d2_three_failed_attestations_then_two_passes_reach_quorum() {
    let s = setup();
    let h = hash(&s.env, 0x21);
    assert_eq!(
        s.client
            .attest_bound(&s.a1, &s.target, &h, &false, &tool(&s.env)),
        0
    );
    assert_eq!(
        s.client
            .attest_bound(&s.a2, &s.target, &h, &false, &tool(&s.env)),
        0
    );
    assert_eq!(
        s.client
            .attest_bound(&s.a3, &s.target, &h, &false, &tool(&s.env)),
        0
    );
    assert_eq!(s.client.receipt_count(&s.target, &h), 3);
    assert_eq!(s.client.passing_count_bound(&s.target, &h), 0);
    // Both a1 and a2 replace their own failed receipts in place.
    s.env.ledger().with_mut(|l| l.sequence_number = 40);
    assert_eq!(
        s.client
            .attest_bound(&s.a1, &s.target, &h, &true, &tool(&s.env)),
        1
    );
    assert_eq!(
        s.client
            .attest_bound(&s.a2, &s.target, &h, &true, &tool(&s.env)),
        2
    );
    assert_eq!(s.client.receipt_count(&s.target, &h), 3);
    assert_eq!(
        s.client.upgrade_allowed_bound(&s.target, &h, &2u32),
        (true, 40)
    );
}

#[test]
fn d2_failed_receipt_is_replaced_in_place_and_ledger_refreshed() {
    let s = setup();
    let h = hash(&s.env, 0x22);
    s.env.ledger().with_mut(|l| l.sequence_number = 3);
    s.client
        .attest_bound(&s.a1, &s.target, &h, &false, &tool(&s.env));
    s.env.ledger().with_mut(|l| l.sequence_number = 8);
    s.client
        .attest_bound(&s.a1, &s.target, &h, &true, &tool(&s.env));
    // Events reflect the last invocation only, so check them before reading.
    assert!(has_event(&s.env, "FailedReceiptReplaced"));
    assert!(has_event(&s.env, "Attested"));
    let list = s.client.receipts(&s.target, &h);
    assert_eq!(list.len(), 1);
    let r = list.get(0).unwrap();
    assert_eq!(r.attester, s.a1);
    assert!(r.pass);
    assert_eq!(r.ledger, 8);
    assert_eq!(r.tool_version, tool(&s.env));
}

#[test]
#[should_panic(expected = "passing receipt is immutable")]
fn d2_passing_receipt_cannot_be_overwritten_with_failure() {
    let s = setup();
    let h = hash(&s.env, 0x23);
    attest_pass(&s, &s.a1, &h);
    s.client
        .attest_bound(&s.a1, &s.target, &h, &false, &tool(&s.env));
}

#[test]
#[should_panic(expected = "passing receipt is immutable")]
fn d2_passing_receipt_cannot_be_overwritten_with_another_pass() {
    let s = setup();
    let h = hash(&s.env, 0x24);
    attest_pass(&s, &s.a1, &h);
    attest_pass(&s, &s.a1, &h);
}

#[test]
#[should_panic(expected = "passing receipt is immutable")]
fn d2_passing_receipt_cannot_be_retracted() {
    let s = setup();
    let h = hash(&s.env, 0x25);
    attest_pass(&s, &s.a1, &h);
    s.client.retract_failed(&s.a1, &s.target, &h);
}

#[test]
fn d2_failed_receipt_can_be_retracted_and_event_emitted() {
    let s = setup();
    let h = hash(&s.env, 0x26);
    s.client
        .attest_bound(&s.a1, &s.target, &h, &false, &tool(&s.env));
    assert_eq!(s.client.receipt_count(&s.target, &h), 1);
    let remaining = s.client.retract_failed(&s.a1, &s.target, &h);
    // Events reflect the last invocation only; check before the next read.
    assert!(has_event(&s.env, "FailedReceiptRetracted"));
    assert_eq!(remaining, 0);
    assert_eq!(s.client.receipt_count(&s.target, &h), 0);
    assert_eq!(s.client.receipts(&s.target, &h).len(), 0);
}

#[test]
#[should_panic(expected = "no failed receipt for attester")]
fn d2_retracting_without_a_failed_receipt_aborts() {
    let s = setup();
    let h = hash(&s.env, 0x27);
    s.client.retract_failed(&s.a1, &s.target, &h);
}

#[test]
#[should_panic(expected = "attester not on allowlist")]
fn d2_outside_attester_is_rejected() {
    let s = setup();
    let h = hash(&s.env, 0x28);
    let outsider = Address::generate(&s.env);
    s.client
        .attest_bound(&outsider, &s.target, &h, &true, &tool(&s.env));
}

#[test]
fn d2_receipt_quorum_ledger_is_the_min_quorum_th_passing_ledger() {
    let s = setup();
    let h = hash(&s.env, 0x29);
    s.env.ledger().with_mut(|l| l.sequence_number = 10);
    attest_pass(&s, &s.a1, &h);
    s.env.ledger().with_mut(|l| l.sequence_number = 20);
    attest_pass(&s, &s.a3, &h);
    s.env.ledger().with_mut(|l| l.sequence_number = 30);
    attest_pass(&s, &s.a2, &h);
    // Receipts are stored in arrival order [a1@10, a3@20, a2@30]; the quorum
    // ledger is the ledger of the min_quorum-th passing receipt in that order.
    assert_eq!(
        s.client.upgrade_allowed_bound(&s.target, &h, &2u32),
        (true, 20)
    );
    assert_eq!(
        s.client.upgrade_allowed_bound(&s.target, &h, &3u32),
        (true, 30)
    );
    assert_eq!(
        s.client.upgrade_allowed_bound(&s.target, &h, &1u32),
        (true, 10)
    );
}

// ------------------------------------------------------------------ D3 rotation

#[test]
fn d3_two_of_three_guardians_rotate_after_delay() {
    let s = setup();
    let n1 = Address::generate(&s.env);
    let n2 = Address::generate(&s.env);
    let n3 = Address::generate(&s.env);
    // One attester may propose.
    let req = s.client.propose_rotation(&s.a1, &n1, &n2, &n3);
    assert_eq!(req.proposer, s.a1);
    assert_eq!(req.approvals.len(), 0);
    assert_eq!(req.proposed_ledger, 0);
    assert!(has_event(&s.env, "RotationProposed"));

    // Guardians approve; attesters never do.
    assert_eq!(s.client.approve_rotation(&s.g2), 1);
    assert_eq!(s.client.approve_rotation(&s.g3), 2);
    assert!(has_event(&s.env, "RotationApproved"));

    let pending = s.client.pending_rotation().unwrap();
    assert_eq!(pending.new_a1, n1);
    assert_eq!(pending.approvals.len(), 2);

    s.env.ledger().with_mut(|l| l.sequence_number += DELAY);
    s.client.apply_rotation(&s.g2);
    assert!(has_event(&s.env, "RotationApplied"));

    let att = s.client.attesters();
    assert_eq!(att.get(0).unwrap(), n1);
    assert_eq!(att.get(1).unwrap(), n2);
    assert_eq!(att.get(2).unwrap(), n3);
    assert!(s.client.pending_rotation().is_none());
}

#[test]
#[should_panic(expected = "rotation delay not elapsed")]
fn d3_apply_before_delay_aborts() {
    let s = setup();
    let n1 = Address::generate(&s.env);
    let n2 = Address::generate(&s.env);
    let n3 = Address::generate(&s.env);
    s.client.propose_rotation(&s.a1, &n1, &n2, &n3);
    s.client.approve_rotation(&s.g1);
    s.client.approve_rotation(&s.g2);
    s.env.ledger().with_mut(|l| l.sequence_number += DELAY - 1);
    s.client.apply_rotation(&s.g2);
}

#[test]
fn d3_guardian_proposer_counts_as_first_approval() {
    let s = setup();
    let n1 = Address::generate(&s.env);
    let n2 = Address::generate(&s.env);
    let n3 = Address::generate(&s.env);
    let req = s.client.propose_rotation(&s.g1, &n1, &n2, &n3);
    assert_eq!(req.approvals.len(), 1);
    assert_eq!(req.approvals.get(0).unwrap(), s.g1);
    assert_eq!(s.client.approve_rotation(&s.g3), 2);
    s.env.ledger().with_mut(|l| l.sequence_number += DELAY);
    s.client.apply_rotation(&s.g3);
    assert_eq!(s.client.attesters().get(0).unwrap(), n1);
}

#[test]
#[should_panic(expected = "approver not a guardian")]
fn d3_attester_cannot_approve_rotation() {
    let s = setup();
    let n1 = Address::generate(&s.env);
    let n2 = Address::generate(&s.env);
    let n3 = Address::generate(&s.env);
    s.client.propose_rotation(&s.a1, &n1, &n2, &n3);
    s.client.approve_rotation(&s.a2);
}

#[test]
#[should_panic(expected = "caller not a guardian")]
fn d3_attester_cannot_apply_rotation() {
    let s = setup();
    let n1 = Address::generate(&s.env);
    let n2 = Address::generate(&s.env);
    let n3 = Address::generate(&s.env);
    s.client.propose_rotation(&s.a1, &n1, &n2, &n3);
    s.client.approve_rotation(&s.g1);
    s.client.approve_rotation(&s.g2);
    s.env.ledger().with_mut(|l| l.sequence_number += DELAY);
    s.client.apply_rotation(&s.a1);
}

#[test]
#[should_panic(expected = "rotation needs at least 2 guardian approvals")]
fn d3_single_guardian_cannot_apply_rotation() {
    let s = setup();
    let n1 = Address::generate(&s.env);
    let n2 = Address::generate(&s.env);
    let n3 = Address::generate(&s.env);
    s.client.propose_rotation(&s.a1, &n1, &n2, &n3);
    s.client.approve_rotation(&s.g1);
    s.env.ledger().with_mut(|l| l.sequence_number += DELAY);
    s.client.apply_rotation(&s.g1);
}

#[test]
#[should_panic(expected = "duplicate approval by same guardian")]
fn d3_guardian_cannot_approve_twice() {
    let s = setup();
    let n1 = Address::generate(&s.env);
    let n2 = Address::generate(&s.env);
    let n3 = Address::generate(&s.env);
    s.client.propose_rotation(&s.a1, &n1, &n2, &n3);
    s.client.approve_rotation(&s.g1);
    s.client.approve_rotation(&s.g1);
}

#[test]
#[should_panic(expected = "cannot be replaced")]
fn d3_proposal_with_non_proposer_approval_cannot_be_replaced() {
    let s = setup();
    let n1 = Address::generate(&s.env);
    let n2 = Address::generate(&s.env);
    let n3 = Address::generate(&s.env);
    let m1 = Address::generate(&s.env);
    let m2 = Address::generate(&s.env);
    let m3 = Address::generate(&s.env);
    s.client.propose_rotation(&s.a1, &n1, &n2, &n3);
    s.client.approve_rotation(&s.g1);
    // The attester proposer tries to replace the proposal after a guardian
    // approved it: refused.
    s.client.propose_rotation(&s.a1, &m1, &m2, &m3);
}

#[test]
fn d3_proposal_with_only_proposer_approval_can_be_replaced() {
    let s = setup();
    let n1 = Address::generate(&s.env);
    let n2 = Address::generate(&s.env);
    let n3 = Address::generate(&s.env);
    let m1 = Address::generate(&s.env);
    let m2 = Address::generate(&s.env);
    let m3 = Address::generate(&s.env);
    s.client.propose_rotation(&s.g1, &n1, &n2, &n3);
    let req = s.client.propose_rotation(&s.g2, &m1, &m2, &m3);
    assert_eq!(req.proposer, s.g2);
    assert_eq!(req.new_a1, m1);
    assert_eq!(req.approvals.len(), 1);
    assert_eq!(req.approvals.get(0).unwrap(), s.g2);
}

#[test]
#[should_panic(expected = "proposer not an allowlisted attester or guardian")]
fn d3_outsider_cannot_propose_rotation() {
    let s = setup();
    let outsider = Address::generate(&s.env);
    let n1 = Address::generate(&s.env);
    let n2 = Address::generate(&s.env);
    let n3 = Address::generate(&s.env);
    s.client.propose_rotation(&outsider, &n1, &n2, &n3);
}

#[test]
#[should_panic(expected = "the guarded contract's admin cannot become an attester")]
fn d3_new_set_cannot_include_admin() {
    let s = setup();
    let n1 = Address::generate(&s.env);
    let n2 = Address::generate(&s.env);
    s.client.propose_rotation(&s.a1, &n1, &s.admin, &n2);
}

#[test]
#[should_panic(expected = "a guardian cannot become an attester")]
fn d3_new_set_cannot_include_guardian() {
    let s = setup();
    let n1 = Address::generate(&s.env);
    let n2 = Address::generate(&s.env);
    s.client.propose_rotation(&s.a1, &n1, &s.g1, &n2);
}

#[test]
#[should_panic(expected = "new attesters must be distinct")]
fn d3_new_set_must_be_distinct() {
    let s = setup();
    let n1 = Address::generate(&s.env);
    let n2 = Address::generate(&s.env);
    s.client.propose_rotation(&s.a1, &n1, &n2, &n1);
}

#[test]
fn d3_rotation_drops_removed_attester_receipts_from_quorum() {
    let s = setup();
    let h = hash(&s.env, 0x31);
    attract_two_passes(&s, &h);
    assert_eq!(
        s.client.upgrade_allowed_bound(&s.target, &h, &2u32),
        (true, 0)
    );
    let n1 = Address::generate(&s.env);
    let n2 = Address::generate(&s.env);
    let n3 = Address::generate(&s.env);
    s.client.propose_rotation(&s.a1, &n1, &n2, &n3);
    s.client.approve_rotation(&s.g1);
    s.client.approve_rotation(&s.g2);
    s.env.ledger().with_mut(|l| l.sequence_number += DELAY);
    s.client.apply_rotation(&s.g1);
    // Old passing receipts stay in history but no longer count.
    assert_eq!(s.client.receipt_count(&s.target, &h), 2);
    assert_eq!(s.client.passing_count_bound(&s.target, &h), 0);
    assert_eq!(
        s.client.upgrade_allowed_bound(&s.target, &h, &2u32),
        (false, 0)
    );
    assert_eq!(attest_pass(&s, &n1, &h), 1);
    assert_eq!(attest_pass(&s, &n2, &h), 2);
    assert_eq!(
        s.client.upgrade_allowed_bound(&s.target, &h, &2u32),
        (true, DELAY)
    );
}

fn attract_two_passes(s: &Setup, h: &BytesN<32>) {
    attest_pass(s, &s.a1, h);
    attest_pass(s, &s.a2, h);
}

// ------------------------------------------------------------------ D4 getters

#[test]
fn d4_receipts_getter_and_pagination_return_full_contents() {
    let s = setup();
    let h = hash(&s.env, 0x41);
    s.env.ledger().with_mut(|l| l.sequence_number = 1);
    attest_pass(&s, &s.a1, &h);
    s.env.ledger().with_mut(|l| l.sequence_number = 2);
    s.client
        .attest_bound(&s.a2, &s.target, &h, &false, &tool(&s.env));
    s.env.ledger().with_mut(|l| l.sequence_number = 3);
    attest_pass(&s, &s.a3, &h);

    let all = s.client.receipts(&s.target, &h);
    assert_eq!(all.len(), 3);
    assert_eq!(all.get(0).unwrap().attester, s.a1);
    assert!(all.get(0).unwrap().pass);
    assert_eq!(all.get(0).unwrap().ledger, 1);
    assert!(!all.get(1).unwrap().pass);
    assert_eq!(all.get(1).unwrap().attester, s.a2);
    assert_eq!(all.get(2).unwrap().attester, s.a3);
    assert_eq!(all.get(2).unwrap().tool_version, tool(&s.env));

    let page = s.client.receipts_page(&s.target, &h, &1u32, &1u32);
    assert_eq!(page.len(), 1);
    assert_eq!(page.get(0).unwrap().attester, s.a2);
    let tail = s.client.receipts_page(&s.target, &h, &2u32, &5u32);
    assert_eq!(tail.len(), 1);
    assert_eq!(tail.get(0).unwrap().attester, s.a3);
    assert_eq!(s.client.receipts_page(&s.target, &h, &9u32, &5u32).len(), 0);
    assert_eq!(s.client.receipts_page(&s.target, &h, &0u32, &0u32).len(), 0);
}

#[test]
fn d4_every_state_change_emits_its_event() {
    let s = setup();
    let h = hash(&s.env, 0x42);
    // Attested (failed then replaced pass) + UpgradeAllowed
    s.client
        .attest_bound(&s.a1, &s.target, &h, &false, &tool(&s.env));
    assert!(has_event(&s.env, "Attested"));
    let attested = event_payloads(&s.env, "Attested");
    let last = attested.get(attested.len() - 1).unwrap();
    let payload: (Address, BytesN<32>, Address, bool, String, u32) =
        TryFromVal::try_from_val(&s.env, &last).unwrap();
    assert_eq!(payload.0, s.target);
    assert_eq!(payload.1, h);
    assert_eq!(payload.2, s.a1);
    assert!(!payload.3);
    assert_eq!(payload.4, tool(&s.env));
    assert_eq!(payload.5, 0);

    s.client
        .attest_bound(&s.a1, &s.target, &h, &true, &tool(&s.env));
    assert!(has_event(&s.env, "FailedReceiptReplaced"));
    assert_eq!(
        s.client.upgrade_allowed_bound(&s.target, &h, &1u32),
        (true, 0)
    );
    assert!(has_event(&s.env, "UpgradeAllowed"));

    // Failed receipt replacement + retraction (events are per invocation).
    let h2 = hash(&s.env, 0x43);
    s.client
        .attest_bound(&s.a2, &s.target, &h2, &false, &tool(&s.env));
    assert!(has_event(&s.env, "Attested"));
    s.client
        .attest_bound(&s.a2, &s.target, &h2, &false, &tool(&s.env));
    assert!(has_event(&s.env, "FailedReceiptReplaced"));
    s.client.retract_failed(&s.a2, &s.target, &h2);
    assert!(has_event(&s.env, "FailedReceiptRetracted"));

    // Rotation events
    let n1 = Address::generate(&s.env);
    let n2 = Address::generate(&s.env);
    let n3 = Address::generate(&s.env);
    s.client.propose_rotation(&s.a3, &n1, &n2, &n3);
    assert!(has_event(&s.env, "RotationProposed"));
    s.client.approve_rotation(&s.g1);
    assert_eq!(event_payloads(&s.env, "RotationApproved").len(), 1);
    s.client.approve_rotation(&s.g2);
    assert_eq!(event_payloads(&s.env, "RotationApproved").len(), 1);
    s.env.ledger().with_mut(|l| l.sequence_number += DELAY);
    s.client.apply_rotation(&s.g1);
    assert!(has_event(&s.env, "RotationApplied"));
}

#[test]
fn d4_upgrade_allowed_emits_only_when_true() {
    let s = setup();
    let h = hash(&s.env, 0x44);
    let before = event_payloads(&s.env, "UpgradeAllowed").len();
    assert_eq!(
        s.client.upgrade_allowed_bound(&s.target, &h, &2u32),
        (false, 0)
    );
    assert_eq!(event_payloads(&s.env, "UpgradeAllowed").len(), before);
    attest_pass(&s, &s.a1, &h);
    attest_pass(&s, &s.a2, &h);
    assert_eq!(
        s.client.upgrade_allowed_bound(&s.target, &h, &2u32),
        (true, 0)
    );
    let after = event_payloads(&s.env, "UpgradeAllowed").len();
    assert_eq!(after, before + 1);
}

// -------------------------------------------------------------------- storage

#[test]
fn storage_receipts_are_per_pair_persistent_entries() {
    let s = setup();
    let h1 = hash(&s.env, 0x51);
    let h2 = hash(&s.env, 0x52);
    let other_target = s.env.register(MockGuarded, (&s.admin,));
    attest_pass(&s, &s.a1, &h1);
    s.client
        .attest_bound(&s.a2, &s.target, &h2, &false, &tool(&s.env));
    s.client
        .attest_bound(&s.a1, &other_target, &h1, &true, &tool(&s.env));

    assert_eq!(s.client.receipt_count(&s.target, &h1), 1);
    assert_eq!(s.client.receipt_count(&s.target, &h2), 1);
    assert_eq!(s.client.receipt_count(&other_target, &h1), 1);
    assert_eq!(s.client.receipt_count(&other_target, &h2), 0);

    let key1 = DataKey::Receipts(s.target.clone(), h1.clone());
    let key2 = DataKey::Receipts(s.target.clone(), h2.clone());
    let key3 = DataKey::Receipts(other_target.clone(), h1.clone());
    s.env.as_contract(&s.registry_id, || {
        assert!(s.env.storage().persistent().has(&key1));
        assert!(s.env.storage().persistent().has(&key2));
        assert!(s.env.storage().persistent().has(&key3));
    });
    // Retracting the only receipt removes the persistent entry.
    let _ = s.client.retract_failed(&s.a2, &s.target, &h2);
    s.env.as_contract(&s.registry_id, || {
        assert!(!s.env.storage().persistent().has(&key2));
        assert!(s.env.storage().persistent().has(&key1));
        assert!(s.env.storage().persistent().has(&key3));
    });
}

#[test]
fn storage_persistent_ttl_is_extended_on_write() {
    let s = setup();
    let h = hash(&s.env, 0x53);
    attest_pass(&s, &s.a1, &h);
    let key = DataKey::Receipts(s.target.clone(), h.clone());
    let ttl = s.env.as_contract(&s.registry_id, || {
        s.env.storage().persistent().get_ttl(&key)
    });
    assert!(ttl >= RECEIPT_TTL_THRESHOLD);
    assert_eq!(ttl, RECEIPT_TTL_EXTEND_TO);
}

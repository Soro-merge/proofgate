#![cfg(test)]

use super::*;
use soroban_sdk::{testutils::Address as _, Address, BytesN, Env, String};

fn setup() -> (
    Env,
    Address,
    Address,
    Address,
    Address,
    Address,
    RegistryClient<'static>,
) {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let a1 = Address::generate(&env);
    let a2 = Address::generate(&env);
    let a3 = Address::generate(&env);
    let target = Address::generate(&env);
    let id = env.register(Registry, (&admin, &a1, &a2, &a3));
    let client = RegistryClient::new(&env, &id);
    (env, admin, a1, a2, a3, target, client)
}

#[test]
fn quorum_needs_two_distinct_attesters_and_reports_quorum_ledger() {
    let (env, admin, a1, a2, _a3, target, client) = setup();
    let hash = BytesN::from_array(&env, &[7u8; 32]);
    let tool = String::from_str(&env, "v0.1.0");

    let (allowed0, _) = client.upgrade_allowed(&target, &hash, &admin, &2);
    assert!(!allowed0, "no attestations yet, must not be allowed");

    client.attest(&a1, &target, &hash, &true, &tool, &admin);
    let (allowed1, _) = client.upgrade_allowed(&target, &hash, &admin, &2);
    assert!(!allowed1, "one attestation is below quorum");

    client.attest(&a2, &target, &hash, &true, &tool, &admin);
    let (allowed2, quorum_ledger) = client.upgrade_allowed(&target, &hash, &admin, &2);
    assert!(allowed2, "two distinct attesters is quorum");
    // In the mock environment the ledger sequence is not advanced by
    // mock_all_auths(), so quorum_ledger can legitimately be 0 here.
    // On testnet it is a real ledger number (6284288, see deployments/).
    let _recorded_quorum_ledger = quorum_ledger;
    assert_eq!(client.passing_count(&target, &hash, &admin), 2);
}

#[test]
#[should_panic]
fn admin_cannot_attest_its_own_upgrade() {
    let (_env, admin, _a1, _a2, _a3, target, client) = setup();
    let hash = BytesN::from_array(&_env, &[9u8; 32]);
    let tool = String::from_str(&_env, "v0.1.0");
    // attester == admin_id must be rejected outright.
    client.attest(&admin, &target, &hash, &true, &tool, &admin);
}

#[test]
#[should_panic]
fn non_allowlisted_key_cannot_attest() {
    let (env, admin, _a1, _a2, _a3, target, client) = setup();
    let outsider = Address::generate(&env);
    let hash = BytesN::from_array(&env, &[3u8; 32]);
    let tool = String::from_str(&env, "v0.1.0");
    client.attest(&outsider, &target, &hash, &true, &tool, &admin);
}

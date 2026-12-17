#![cfg(test)]

use super::*;
use soroban_sdk::{testutils::Address as _, Address, BytesN, Env};

#[test]
fn constructor_stores_policy_and_version_is_one() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let registry = Address::generate(&env);
    let id = env.register(GuardedContract, (&admin, &registry, 2u32));
    let client = GuardedContractClient::new(&env, &id);

    assert_eq!(client.version(), 1);
    assert_eq!(client.admin(), admin);
    assert_eq!(client.registry(), registry);
    assert_eq!(client.delay_ledgers(), 2);
}

#[test]
#[should_panic]
fn upgrade_without_any_attestation_is_refused() {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    // A real registry address is not needed: the quorum assertion must fail
    // before any deployer call happens.
    let registry = Address::generate(&env);
    let id = env.register(GuardedContract, (&admin, &registry, 2u32));
    let client = GuardedContractClient::new(&env, &id);
    let hash = BytesN::from_array(&env, &[1u8; 32]);
    client.upgrade(&hash);
}

#![no_std]

//! Consumer example contract for Proofgate action testing.
//!
//! This contract is intentionally vulnerable so the action's expected-fail
//\! run demonstrates a real block. A corrected version (in `fixed/`) shows
//\! the expected-pass run.

use soroban_sdk::{contract, contractimpl, contracttype, Address, BytesN, Env};

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Registry,
    Delay,
}

#[contract]
pub struct VulnerableTreasury;

#[contractimpl]
impl VulnerableTreasury {
    pub fn __constructor(env: Env, admin: Address) {
        env.storage().instance().set(&DataKey::Admin, &admin);
    }

    // PROBLEM 1: upgrade lost its require_auth
    pub fn upgrade(env: Env, new_wasm_hash: BytesN<32>) {
        env.deployer().update_current_contract(new_wasm_hash);
    }

    // PROBLEM 2: pay lost its require_auth
    pub fn pay(env: Env, to: Address) {
        let _ = to;
    }

    // PROBLEM 3: balance was deleted entirely
}

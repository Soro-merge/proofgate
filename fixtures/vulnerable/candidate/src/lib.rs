#![no_std]
//! Vulnerable candidate: five independent upgrade hazards, one per rule.

use soroban_sdk::{contract, contractimpl, contracttype, Address, BytesN, Env};

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Registry,
    Admin,
    Delay,
}

#[contract]
pub struct Treasury;

#[contractimpl]
impl Treasury {
    pub fn __constructor(env: Env, admin: Address) {
        env.storage().instance().set(&DataKey::Admin, &admin);
    }

    /// UG001: upgrade lost its require_auth.
    pub fn upgrade(env: Env, new_wasm_hash: BytesN<32>) {
        env.deployer().update_current_contract(new_wasm_hash);
    }

    /// UG002: pay lost its require_auth, and UG004: signature changed.
    pub fn pay(env: Env, to: Address) {
        let _ = to;
    }

    /// UG003: `balance` was deleted entirely.
}

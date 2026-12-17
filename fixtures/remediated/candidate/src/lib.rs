#![no_std]
//! Remediated candidate: only backward-compatible changes.
//!
//! - upgrade keeps its require_auth
//! - a new read-only entry point is ADDED (never removed)
//! - a new DataKey variant is APPENDED (never reordered)
//! Expected scanner verdict: pass, zero findings.

use soroban_sdk::{contract, contractimpl, contracttype, Address, BytesN, Env};

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Registry,
    Delay,
    /// Appended at the end: existing discriminants are unchanged.
    Oracle,
}

#[contract]
pub struct Treasury;

#[contractimpl]
impl Treasury {
    pub fn __constructor(env: Env, admin: Address) {
        env.storage().instance().set(&DataKey::Admin, &admin);
    }

    pub fn upgrade(env: Env, new_wasm_hash: BytesN<32>) {
        let admin: Address = env.storage().instance().get(&DataKey::Admin).unwrap();
        admin.require_auth();
        env.deployer().update_current_contract(new_wasm_hash);
    }

    pub fn pay(env: Env, to: Address, amount: i128) {
        to.require_auth();
        let _ = amount;
    }

    pub fn balance(env: Env, of: Address) -> i128 {
        let _ = of;
        0
    }

    /// New read-only helper; adding entry points is backward compatible.
    pub fn version() -> u32 {
        2
    }
}

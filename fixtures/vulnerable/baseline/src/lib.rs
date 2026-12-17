#![no_std]
//! Baseline treasury contract (scanner fixture).
//!
//! This is a *source* fixture for `guard scan`; it is not a build target.

use soroban_sdk::{contract, contractimpl, contracttype, Address, BytesN, Env};

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Registry,
    Delay,
}

#[contract]
pub struct Treasury;

#[contractimpl]
impl Treasury {
    pub fn __constructor(env: Env, admin: Address) {
        env.storage().instance().set(&DataKey::Admin, &admin);
    }

    /// Admin-gated upgrade: the safe pattern we expect to survive upgrades.
    pub fn upgrade(env: Env, new_wasm_hash: BytesN<32>) {
        let admin: Address = env.storage().instance().get(&DataKey::Admin).unwrap();
        admin.require_auth();
        env.deployer().update_current_contract(new_wasm_hash);
    }

    /// Move funds. Always requires the owner's signature.
    pub fn pay(env: Env, to: Address, amount: i128) {
        to.require_auth();
        let _ = amount;
    }

    /// Read-only balance helper.
    pub fn balance(env: Env, of: Address) -> i128 {
        let _ = of;
        0
    }
}

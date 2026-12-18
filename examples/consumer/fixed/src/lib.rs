#![no_std]

//! Fixed consumer example contract - all vulnerabilities remediated.

use soroban_sdk::{contract, contractimpl, contracttype, Address, BytesN, Env};

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Registry,
    Delay,
    Oracle,
}

#[contract]
pub struct FixedTreasury;

#[contractimpl]
impl FixedTreasury {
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

    pub fn version() -> u32 {
        2
    }
}

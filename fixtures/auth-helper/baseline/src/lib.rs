//! auth-helper baseline: Vault with direct require_auth

use soroban_sdk::{contract, contractimpl, contracttype, Address, BytesN, Env};

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Registry,
    Delay,
}

#[contract]
pub struct Vault;

#[contractimpl]
impl Vault {
    /// Admin-gated upgrade: direct require_auth in body.
    pub fn upgrade(env: Env, admin: Address, new_wasm_hash: BytesN<32>) {
        admin.require_auth();
        env.deployer().update_current_contract(new_wasm_hash);
    }

    /// Move funds. Always requires the owner's signature.
    pub fn set_fee(env: Env, admin: Address, fee: i128) {
        admin.require_auth();
    }
}

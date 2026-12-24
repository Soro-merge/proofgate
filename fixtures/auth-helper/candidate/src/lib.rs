//! auth-helper candidate: Vault delegating to auth::require_admin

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
    /// Admin-gated upgrade: delegates to auth::require_auth helper.
    pub fn upgrade(env: Env, admin: Address, new_wasm_hash: BytesN<32>) {
        auth::require_admin(&env, &admin);
        env.deployer().update_current_contract(new_wasm_hash);
    }

    /// Move funds. Always requires the owner's signature.
    pub fn set_fee(env: Env, admin: Address, fee: i128) {
        auth::require_admin(&env, &admin);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::{Address, Env, BytesN};

    // Canary: auth-less upgrade that should be excluded from scanning.
    pub fn upgrade_no_auth(env: Env, admin: Address, new_wasm_hash: BytesN<32>) {
        env.deployer().update_current_contract(new_wasm_hash);
    }

    // DataKey reordering canary (cfg test only).
    enum DataKey {
        Delay,
        Admin,
        Registry,
    }
}

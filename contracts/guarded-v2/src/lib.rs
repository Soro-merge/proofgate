#![no_std]

//! Guarded contract v2 (G5, D5) for the hardened registry.
//!
//! The frozen `contracts/guarded` crate stays untouched. This crate keeps the
//! same `upgrade()` gate (admin auth, registry quorum for the exact candidate
//! hash, review delay since quorum formed, then
//! `update_current_contract_wasm`) with three changes:
//!
//! - the constructor validates `delay_ledgers >= 1`;
//! - `min_quorum` is a constructor argument bounded `1..=3`;
//! - `upgrade()` calls the hardened registry's `upgrade_allowed_for` entrypoint
//!   with the guarded contract's own stored admin, avoiding the Soroban
//!   contract-re-entry error that occurred with `upgrade_allowed_bound`.
//!
//! The registry stores the admin separately, so the guarded contract passes its
//! stored admin to avoid re-entry during cross-contract calls.

use soroban_sdk::{
    contract, contractimpl, contracttype, Address, BytesN, Env, IntoVal, Symbol, Val, Vec,
};

const MAX_ATTESTERS: u32 = 3;

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Registry,
    /// Ledgers that must pass between quorum and upgrade.
    DelayLedgers,
    /// Attestations required, fixed at construction (1..=MAX_ATTESTERS).
    MinQuorum,
}

#[contract]
pub struct GuardedV2;

#[contractimpl]
impl GuardedV2 {
    pub fn __constructor(
        env: Env,
        admin: Address,
        registry: Address,
        delay_ledgers: u32,
        min_quorum: u32,
    ) {
        assert!(delay_ledgers >= 1, "delay_ledgers must be >= 1");
        assert!(
            (1..=MAX_ATTESTERS).contains(&min_quorum),
            "min_quorum must be between 1 and 3"
        );
        let s = env.storage().instance();
        s.set(&DataKey::Admin, &admin);
        s.set(&DataKey::Registry, &registry);
        s.set(&DataKey::DelayLedgers, &delay_ledgers);
        s.set(&DataKey::MinQuorum, &min_quorum);
    }

    pub fn version() -> u32 {
        2
    }

    /// The stored admin. The hardened registry reads this getter through a
    /// cross-contract call at attestation and gate-check time (D1).
    pub fn admin(env: Env) -> Address {
        env.storage().instance().get(&DataKey::Admin).unwrap()
    }

    pub fn registry(env: Env) -> Address {
        env.storage().instance().get(&DataKey::Registry).unwrap()
    }

    pub fn delay_ledgers(env: Env) -> u32 {
        env.storage()
            .instance()
            .get(&DataKey::DelayLedgers)
            .unwrap()
    }

    pub fn min_quorum(env: Env) -> u32 {
        env.storage().instance().get(&DataKey::MinQuorum).unwrap()
    }

    /// The only way to change this contract's code. Fails unless the hardened
    /// registry reports a passing quorum for `new_wasm_hash` and the review delay has
    /// elapsed since the quorum ledger.
    pub fn upgrade(env: Env, new_wasm_hash: BytesN<32>) {
        let admin: Address = env.storage().instance().get(&DataKey::Admin).unwrap();
        let registry: Address = env.storage().instance().get(&DataKey::Registry).unwrap();
        let delay: u32 = env
            .storage()
            .instance()
            .get(&DataKey::DelayLedgers)
            .unwrap();
        let min_quorum: u32 = env.storage().instance().get(&DataKey::MinQuorum).unwrap();

        admin.require_auth();

        let args: Vec<Val> = Vec::from_array(
            &env,
            [
                env.current_contract_address().into_val(&env),
                new_wasm_hash.clone().into_val(&env),
                admin.clone().into_val(&env),
                min_quorum.into_val(&env),
            ],
        );
        let (allowed, quorum_ledger) = env.invoke_contract::<(bool, u32)>(
            &registry,
            &Symbol::new(&env, "upgrade_allowed_for"),
            args,
        );
        assert!(
            allowed,
            "Upgrade Guard: no passing attestation quorum for this wasm hash"
        );
        let earliest = quorum_ledger.saturating_add(delay);
        assert!(
            env.ledger().sequence() >= earliest,
            "Upgrade Guard: review delay not elapsed (quorum at ledger {}, earliest upgrade ledger {})",
            quorum_ledger,
            earliest
        );
        env.deployer()
            .update_current_contract(soroban_sdk::ContractExecutable::Wasm(new_wasm_hash));
    }
}

#[cfg(test)]
mod test;

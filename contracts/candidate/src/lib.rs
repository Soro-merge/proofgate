#![no_std]

//! Candidate wasm (v2) - what the guarded contract upgrades TO.
//!
//! Identical storage layout and entry points to `guarded` v1, with
//! `version()` returning 2. Deployed as the "new wasm" in the blocked and
//! allowed upgrade transactions. After the upgrade this code is live, so it
//! must keep the same `upgrade` gate: the upgraded contract is still guarded.

use soroban_sdk::{
    contract, contractimpl, contracttype, Address, BytesN, Env, IntoVal, Symbol, Vec,
};

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Registry,
    DelayLedgers,
    MinQuorum,
}

#[contract]
pub struct GuardedContract;

#[contractimpl]
impl GuardedContract {
    pub fn __constructor(env: Env, admin: Address, registry: Address, delay_ledgers: u32) {
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::Registry, &registry);
        env.storage()
            .instance()
            .set(&DataKey::DelayLedgers, &delay_ledgers);
        env.storage().instance().set(&DataKey::MinQuorum, &2u32);
    }

    pub fn version() -> u32 {
        2
    }

    /// The stored admin, for inspection from the CLI.
    pub fn admin(env: Env) -> Address {
        env.storage().instance().get(&DataKey::Admin).unwrap()
    }

    /// The stored registry address, for inspection from the CLI.
    pub fn registry(env: Env) -> Address {
        env.storage().instance().get(&DataKey::Registry).unwrap()
    }

    /// The enforced review delay in ledgers.
    pub fn delay_ledgers(env: Env) -> u32 {
        env.storage()
            .instance()
            .get(&DataKey::DelayLedgers)
            .unwrap()
    }

    /// The upgraded contract stays guarded: same gate as v1.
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

        let args: Vec<soroban_sdk::Val> = Vec::from_array(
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
            &Symbol::new(&env, "upgrade_allowed"),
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

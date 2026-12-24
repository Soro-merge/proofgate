//! type-break candidate: pay amount and tally return type changed

use soroban_sdk::{contract, contractimpl, contracttype, Address, BytesN, Env};

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Registry,
    Delay,
}

#[contract]
pub struct Ledger;

#[contractimpl]
impl Ledger {
    /// Move funds. Always requires the owner's signature.
    pub fn pay(env: Env, to: Address, amount: u64) {
        to.require_auth();
    }

    /// Record a step tally.
    pub fn tally(env: Env, step: u32) -> u64 {
        let _ = env;
        let mut count: u64 = 0;
        for _ in 0..step {
            count += 1;
        }
        count
    }
}

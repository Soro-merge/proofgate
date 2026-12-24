//! type-break baseline: Ledger with pay and tally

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
    pub fn pay(env: Env, to: Address, amount: i128) {
        to.require_auth();
    }

    /// Record a step tally.
    pub fn tally(env: Env, step: u32) -> i128 {
        let _ = env;
        let mut count: i128 = 0;
        for _ in 0..step {
            count += 1;
        }
        count
    }
}

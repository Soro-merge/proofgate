//! auth helper: require_admin checks admin authorisation.

use soroban_sdk::{contract, contractimpl, Address, Env};

#[contract]
pub mod require_admin {
    use super::*;

    /// Require that the admin has signed.
    pub fn require_admin(env: Env, admin: &Address) {
        admin.require_auth();
    }
}

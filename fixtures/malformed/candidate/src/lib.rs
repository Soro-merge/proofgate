#![no_std]
//! Deliberately malformed input: unclosed function body.
//! `guard scan` must return a controlled error (exit code 2), never panic.

use soroban_sdk::{contract, contractimpl, Address, Env};

#[contract]
pub struct Broken;

#[contractimpl]
impl Broken {
    pub fn upgrade(env: Env, admin: Address) {
        admin.require_auth();
        env.deployer().update_current_contract(new_wasm_hash);

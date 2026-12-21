#![no_std]
use soroban_sdk::{contract, contracterror, contractevent, contractimpl, contracttype, Address, Env};

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    pub owner: Address,
    pub amount: i128,
    pub flags: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Mode {
    Off = 0,
    On = 1,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Choice {
    None,
    Single(u32),
    Pair(Address, i128),
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Fail {
    Denied = 7,
}

#[contractevent]
#[derive(Clone, Debug)]
pub struct Transfer {
    #[topic]
    pub from: Address,
    pub amount: i128,
}

#[contract]
pub struct Probe;

#[contractimpl]
impl Probe {
    pub fn record(_env: Env, owner: Address) -> Record {
        Record { owner, amount: 5, flags: 1 }
    }
    pub fn mode(_env: Env) -> Mode {
        Mode::Off
    }
    pub fn choose(_env: Env, c: Choice) -> Choice {
        c
    }
    pub fn check(_env: Env, ok: bool) -> Result<u32, Fail> {
        if ok { Ok(1) } else { Err(Fail::Denied) }
    }
    pub fn emit(env: Env, from: Address) {
        Transfer { from, amount: 5 }.publish(&env);
    }
}

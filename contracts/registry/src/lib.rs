#![no_std]

//! Attestation registry for the Upgrade Guard spike.
//!
//! Three immutable allowlisted attesters record pass/fail receipts for a
//! (contract_id, wasm_hash) pair. The guarded contract's admin can never
//! count toward its own quorum, and the allowlist cannot change after
//! construction, so no key-holder can capture the gate.

use soroban_sdk::{contract, contractimpl, contracttype, Address, BytesN, Env, Map, String, Vec};

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Attester1,
    Attester2,
    Attester3,
    /// Map<(contract_id, wasm_hash), Vec<Receipt>>
    Receipts,
}

#[contracttype]
#[derive(Clone, Debug)]
struct Receipt {
    attester: Address,
    pass: bool,
    tool_version: String,
    ledger: u32,
}

#[contract]
pub struct Registry;

const MAX_ATTESTERS: u32 = 3;

#[contractimpl]
impl Registry {
    pub fn __constructor(env: Env, admin: Address, a1: Address, a2: Address, a3: Address) {
        assert!(
            a1 != a2 && a2 != a3 && a1 != a3,
            "attesters must be distinct"
        );
        assert!(
            a1 != admin && a2 != admin && a3 != admin,
            "the guarded contract's admin cannot be an attester"
        );
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::Attester1, &a1);
        env.storage().instance().set(&DataKey::Attester2, &a2);
        env.storage().instance().set(&DataKey::Attester3, &a3);
        env.storage().instance().set(
            &DataKey::Receipts,
            &Map::<(Address, BytesN<32>), Vec<Receipt>>::new(&env),
        );
    }

    fn receipts(env: &Env) -> Map<(Address, BytesN<32>), Vec<Receipt>> {
        env.storage()
            .instance()
            .get(&DataKey::Receipts)
            .unwrap_or_else(|| Map::new(env))
    }

    fn allowlisted(env: &Env, a: &Address) -> bool {
        let k = [DataKey::Attester1, DataKey::Attester2, DataKey::Attester3];
        k.iter().any(|key| {
            env.storage()
                .instance()
                .get::<_, Address>(key)
                .map(|x| &x == a)
                .unwrap_or(false)
        })
    }

    /// Record one attestation. The attester must be allowlisted, must sign,
    /// and must not be the guarded contract's admin.
    ///
    /// Returns the number of valid passing attestations so far.
    pub fn attest(
        env: Env,
        attester: Address,
        contract_id: Address,
        wasm_hash: BytesN<32>,
        pass: bool,
        tool_version: String,
        admin_id: Address,
    ) -> u32 {
        assert!(
            Self::allowlisted(&env, &attester),
            "attester not on allowlist"
        );
        assert!(attester != admin_id, "self-attestation rejected");
        attester.require_auth();

        let key = (contract_id, wasm_hash);
        let mut receipts = Self::receipts(&env);
        let mut list = receipts.get(key.clone()).unwrap_or_else(|| Vec::new(&env));
        assert!(list.len() < MAX_ATTESTERS, "attestation list full");
        for r in list.iter() {
            assert!(
                r.attester != attester,
                "duplicate attestation by same attester"
            );
        }
        list.push_back(Receipt {
            attester,
            pass,
            tool_version,
            ledger: env.ledger().sequence(),
        });
        receipts.set(key.clone(), list);
        env.storage().instance().set(&DataKey::Receipts, &receipts);

        Self::passing_count(env, key.0, key.1, admin_id)
    }

    /// Number of distinct passing attestations, excluding the contract admin.
    pub fn passing_count(
        env: Env,
        contract_id: Address,
        wasm_hash: BytesN<32>,
        admin_id: Address,
    ) -> u32 {
        let key = (contract_id, wasm_hash);
        let receipts = Self::receipts(&env);
        match receipts.get(key) {
            None => 0,
            Some(list) => {
                let mut count = 0u32;
                for r in list.iter() {
                    if r.pass && r.attester != admin_id {
                        count += 1;
                    }
                }
                count
            }
        }
    }

    /// True when at least `min_quorum` distinct allowlisted attesters (none of
    /// them the contract admin) recorded a passing receipt. The second return
    /// value is the ledger at which the min_quorum-th earliest passing
    /// attestation landed - the moment the quorum actually existed.
    pub fn upgrade_allowed(
        env: Env,
        contract_id: Address,
        wasm_hash: BytesN<32>,
        admin_id: Address,
        min_quorum: u32,
    ) -> (bool, u32) {
        assert!((1..=MAX_ATTESTERS).contains(&min_quorum), "bad quorum");
        let key = (contract_id, wasm_hash);
        let receipts = Self::receipts(&env);
        let empty: Vec<Receipt> = Vec::new(&env);
        let list = receipts.get(key).unwrap_or(empty);

        // Receipts are appended in ledger order, so the list is already
        // chronological. The quorum ledger is simply the min_quorum-th
        // earliest passing attestation - no sorting needed.
        let mut passing = 0u32;
        let mut quorum_ledger = 0u32;
        for r in list.iter() {
            if r.pass && r.attester != admin_id {
                passing += 1;
                if passing == min_quorum {
                    quorum_ledger = r.ledger;
                    break;
                }
            }
        }

        if passing < min_quorum {
            return (false, 0);
        }
        (true, quorum_ledger)
    }

    /// Total receipts recorded for a (contract_id, wasm_hash) pair.
    pub fn receipt_count(env: Env, contract_id: Address, wasm_hash: BytesN<32>) -> u32 {
        let key = (contract_id, wasm_hash);
        match Self::receipts(&env).get(key) {
            None => 0,
            Some(list) => list.len(),
        }
    }
}

mod test;

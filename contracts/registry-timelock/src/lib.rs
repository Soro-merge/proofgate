#![no_std]

//! Attestation registry v2: 2-of-3 quorum with a **timelocked attester rotation**.
//!
//! Upgrade-gate behavior is identical to registry v1 for a never-rotated allowlist:
//! `attest`, `passing_count`, `upgrade_allowed` and `receipt_count` keep the v1
//! signatures, so the existing guarded contract can point at this registry unchanged.
//!
//! Rotation (post-v1 E4, see `docs/design/attester-rotation-timelock.md`):
//! - only currently allowlisted attesters can propose, approve or apply;
//! - a proposal needs 2 distinct current-attester approvals (same trust level as the
//!   upgrade quorum) and a constructor-configured timelock (`rotation_delay_ledgers >= 1`);
//! - new attester sets must be 3 distinct addresses, none equal to the `admin_id`
//!   supplied in the call (the guarded contract's admin can never join its own quorum);
//! - quorum counts only receipts from **currently allowlisted** attesters, so a
//!   rotated-out key's old receipts stop counting;
//! - one pending request at a time; a new proposal replaces it and resets approvals.

use soroban_sdk::{contract, contractimpl, contracttype, Address, BytesN, Env, Map, String, Vec};

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct RotationRequest {
    pub new_a1: Address,
    pub new_a2: Address,
    pub new_a3: Address,
    /// Current allowlisted attesters who approved, in approval order.
    pub approvals: Vec<Address>,
    /// Ledger at which the proposal was made; earliest apply ledger is
    /// `proposed_ledger + rotation_delay`.
    pub proposed_ledger: u32,
}

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Attester1,
    Attester2,
    Attester3,
    /// Map<(contract_id, wasm_hash), Vec<Receipt>>
    Receipts,
    /// Constructor-configured timelock for rotations; >= 1.
    RotationDelay,
    /// Option<RotationRequest>
    PendingRotation,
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
const MIN_ROTATION_APPROVALS: u32 = 2;

#[contractimpl]
impl Registry {
    /// Same policy as v1 plus a rotation timelock. Attesters must be distinct and
    /// none of them may be the guarded contract's admin. `rotation_delay_ledgers`
    /// must be >= 1 so a rotation can never land in the same ledger as its proposal.
    pub fn __constructor(
        env: Env,
        admin: Address,
        a1: Address,
        a2: Address,
        a3: Address,
        rotation_delay_ledgers: u32,
    ) {
        assert!(
            a1 != a2 && a2 != a3 && a1 != a3,
            "attesters must be distinct"
        );
        assert!(
            a1 != admin && a2 != admin && a3 != admin,
            "the guarded contract's admin cannot be an attester"
        );
        assert!(rotation_delay_ledgers >= 1, "rotation delay must be >= 1");
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::Attester1, &a1);
        env.storage().instance().set(&DataKey::Attester2, &a2);
        env.storage().instance().set(&DataKey::Attester3, &a3);
        env.storage()
            .instance()
            .set(&DataKey::RotationDelay, &rotation_delay_ledgers);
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
        Self::attesters(env.clone())
            .iter()
            .any(|x: Address| &x == a)
    }

    /// The three currently allowlisted attesters, in slot order.
    pub fn attesters(env: Env) -> Vec<Address> {
        let k = [DataKey::Attester1, DataKey::Attester2, DataKey::Attester3];
        let mut out = Vec::new(&env);
        for key in k.iter() {
            if let Some(a) = env.storage().instance().get::<_, Address>(key) {
                out.push_back(a);
            }
        }
        out
    }

    /// The constructor-configured rotation timelock in ledgers.
    pub fn rotation_delay(env: Env) -> u32 {
        env.storage()
            .instance()
            .get(&DataKey::RotationDelay)
            .unwrap()
    }

    /// The pending rotation request, if any.
    pub fn pending_rotation(env: Env) -> Option<RotationRequest> {
        env.storage().instance().get(&DataKey::PendingRotation)
    }

    fn validate_new_set(n1: &Address, n2: &Address, n3: &Address, admin_id: &Address) {
        assert!(
            n1 != n2 && n2 != n3 && n1 != n3,
            "new attesters must be distinct"
        );
        assert!(
            n1 != admin_id && n2 != admin_id && n3 != admin_id,
            "the guarded contract's admin cannot become an attester"
        );
    }

    /// Propose replacing the attester set. Caller must be a current attester.
    /// Replaces any pending request and resets approvals.
    pub fn propose_rotation(
        env: Env,
        proposer: Address,
        new_a1: Address,
        new_a2: Address,
        new_a3: Address,
        admin_id: Address,
    ) -> RotationRequest {
        assert!(
            Self::allowlisted(&env, &proposer),
            "proposer not allowlisted"
        );
        proposer.require_auth();
        Self::validate_new_set(&new_a1, &new_a2, &new_a3, &admin_id);

        let mut approvals = Vec::new(&env);
        approvals.push_back(proposer);
        let req = RotationRequest {
            new_a1,
            new_a2,
            new_a3,
            approvals,
            proposed_ledger: env.ledger().sequence(),
        };
        env.storage()
            .instance()
            .set(&DataKey::PendingRotation, &req);
        req
    }

    /// Approve the pending rotation. Caller must be a current attester and must
    /// not have approved already.
    pub fn approve_rotation(env: Env, approver: Address, admin_id: Address) -> u32 {
        assert!(
            Self::allowlisted(&env, &approver),
            "approver not allowlisted"
        );
        approver.require_auth();
        let mut req: RotationRequest = env
            .storage()
            .instance()
            .get(&DataKey::PendingRotation)
            .expect("no pending rotation");
        for a in req.approvals.iter() {
            assert!(a != approver, "duplicate approval by same attester");
        }
        req.approvals.push_back(approver);
        env.storage()
            .instance()
            .set(&DataKey::PendingRotation, &req);
        // admin_id participates in the invariant like everywhere else; a mismatched
        // value would make apply() fail its own validation, so re-check it now.
        Self::validate_new_set(&req.new_a1, &req.new_a2, &req.new_a3, &admin_id);
        req.approvals.len()
    }

    /// Apply the pending rotation after the timelock. Caller must be a current
    /// attester; approvals are re-counted (at least 2 distinct), the new set is
    /// re-validated against `admin_id`, and the delay must have elapsed.
    pub fn apply_rotation(env: Env, caller: Address, admin_id: Address) {
        assert!(Self::allowlisted(&env, &caller), "caller not allowlisted");
        caller.require_auth();

        let req: RotationRequest = env
            .storage()
            .instance()
            .get(&DataKey::PendingRotation)
            .expect("no pending rotation");

        // Re-count approvals from currently allowlisted attesters; do not trust
        // the stored list beyond membership.
        let mut distinct = 0u32;
        for a in req.approvals.iter() {
            if Self::allowlisted(&env, &a) {
                distinct += 1;
            }
        }
        assert!(
            distinct >= MIN_ROTATION_APPROVALS,
            "rotation needs at least 2 approvals"
        );

        let delay: u32 = env
            .storage()
            .instance()
            .get(&DataKey::RotationDelay)
            .unwrap();
        let earliest = req.proposed_ledger.saturating_add(delay);
        assert!(
            env.ledger().sequence() >= earliest,
            "rotation delay not elapsed (proposed at ledger {}, earliest apply ledger {})",
            req.proposed_ledger,
            earliest
        );

        Self::validate_new_set(&req.new_a1, &req.new_a2, &req.new_a3, &admin_id);

        env.storage()
            .instance()
            .set(&DataKey::Attester1, &req.new_a1);
        env.storage()
            .instance()
            .set(&DataKey::Attester2, &req.new_a2);
        env.storage()
            .instance()
            .set(&DataKey::Attester3, &req.new_a3);
        env.storage().instance().remove(&DataKey::PendingRotation);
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

    /// Number of distinct passing attestations from **currently allowlisted**
    /// attesters, excluding the contract admin. After a rotation, receipts from
    /// removed attesters no longer count.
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
                    if r.pass && r.attester != admin_id && Self::allowlisted(&env, &r.attester) {
                        count += 1;
                    }
                }
                count
            }
        }
    }

    /// True when at least `min_quorum` distinct currently-allowlisted attesters
    /// (none of them the contract admin) recorded a passing receipt. The second
    /// return value is the ledger at which the min_quorum-th earliest such
    /// passing attestation landed.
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

        let mut passing = 0u32;
        let mut quorum_ledger = 0u32;
        for r in list.iter() {
            if r.pass && r.attester != admin_id && Self::allowlisted(&env, &r.attester) {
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

    /// Total receipts recorded for a (contract_id, wasm_hash) pair (history;
    /// not filtered by the current allowlist).
    pub fn receipt_count(env: Env, contract_id: Address, wasm_hash: BytesN<32>) -> u32 {
        let key = (contract_id, wasm_hash);
        match Self::receipts(&env).get(key) {
            None => 0,
            Some(list) => list.len(),
        }
    }
}

mod test;

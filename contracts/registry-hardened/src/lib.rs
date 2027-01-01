#![no_std]

//! Hardened attestation registry (v3, G5).
//!
//! Additive crate: the shipped `registry` (v1) and `registry-timelock` (v2)
//! sources and prebuilt wasms stay frozen. This crate implements the
//! `docs/design/v5-registry-hardening.md` D1-D5 changes:
//!
//! - D1: the guarded contract's admin is pulled with a cross-contract
//!   `<contract_id>.admin()` call at check time; the caller-supplied `admin_id`
//!   is only accepted by deprecated compatibility shims that abort on mismatch.
//   Soroban exports have a fixed arity per symbol, so the no-admin variants
//!   are exposed as `attest_bound`, `passing_count_bound` and
//!   `upgrade_allowed_bound`; the old names keep the frozen arity and verify
//!   the supplied `admin_id` against the pulled bound admin.
//! - D2: the `MAX_ATTESTERS` cap counts only passing receipts; an attester can
//!   replace its own failed receipt in place and retract it; passing receipts
//!   are immutable.
//! - D3: rotation is a 2-of-3 guardian authority separate from the 2-of-3
//!   attester quorum; a pending proposal with a non-proposer approval cannot
//!   be replaced; the delay is re-checked at apply.
//! - D4: full receipt getters, pagination, `admin()` / `guardians()` getters
//!   and one event per state change (`env.events().publish`).
//! - Storage: receipts live in per-pair persistent entries
//!   `DataKey::Receipts(contract_id, wasm_hash)` instead of one growing
//!   instance-storage map; TTL is extended on every write.

use soroban_sdk::{
    contract, contractimpl, contracttype, Address, BytesN, Env, IntoVal, String, Symbol, Val, Vec,
};

const MAX_ATTESTERS: u32 = 3;
const MIN_ROTATION_APPROVALS: u32 = 2;
const RECEIPT_TTL_THRESHOLD: u32 = 17_280;
const RECEIPT_TTL_EXTEND_TO: u32 = 34_560;

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct RotationRequest {
    pub new_a1: Address,
    pub new_a2: Address,
    pub new_a3: Address,
    /// Current guardians who approved, in approval order. A guardian proposer
    /// is recorded as the first approval; an attester proposer is not.
    pub approvals: Vec<Address>,
    /// Ledger at which the proposal was made; earliest apply ledger is
    /// `proposed_ledger + rotation_delay`.
    pub proposed_ledger: u32,
    /// Address that created the proposal (attester or guardian). Needed to
    /// enforce the anti-griefing rule: a proposal with an approval from anyone
    /// other than the proposer cannot be replaced.
    pub proposer: Address,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct Receipt {
    pub attester: Address,
    pub pass: bool,
    pub tool_version: String,
    pub ledger: u32,
}

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Attester1,
    Attester2,
    Attester3,
    Guardian1,
    Guardian2,
    Guardian3,
    RotationDelay,
    PendingRotation,
    /// Per-pair receipt list in persistent storage (receipt map growth fix).
    Receipts(Address, BytesN<32>),
}

#[contract]
pub struct RegistryHardened;

#[contractimpl]
impl RegistryHardened {
    /// `admin` is the registry's recorded admin (kept for `admin()`,
    /// `retract_failed`/rotation validation and as a second exclusion in
    /// addition to the admin pulled from the guarded contract).
    #[allow(clippy::too_many_arguments)]
    pub fn __constructor(
        env: Env,
        admin: Address,
        a1: Address,
        a2: Address,
        a3: Address,
        g1: Address,
        g2: Address,
        g3: Address,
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
        assert!(
            g1 != g2 && g2 != g3 && g1 != g3,
            "guardians must be distinct"
        );
        assert!(
            g1 != admin && g2 != admin && g3 != admin,
            "the guarded contract's admin cannot be a guardian"
        );
        assert!(
            g1 != a1 && g1 != a2 && g1 != a3,
            "a guardian cannot also be an attester"
        );
        assert!(
            g2 != a1 && g2 != a2 && g2 != a3,
            "a guardian cannot also be an attester"
        );
        assert!(
            g3 != a1 && g3 != a2 && g3 != a3,
            "a guardian cannot also be an attester"
        );
        assert!(rotation_delay_ledgers >= 1, "rotation delay must be >= 1");
        let s = env.storage().instance();
        s.set(&DataKey::Admin, &admin);
        s.set(&DataKey::Attester1, &a1);
        s.set(&DataKey::Attester2, &a2);
        s.set(&DataKey::Attester3, &a3);
        s.set(&DataKey::Guardian1, &g1);
        s.set(&DataKey::Guardian2, &g2);
        s.set(&DataKey::Guardian3, &g3);
        s.set(&DataKey::RotationDelay, &rotation_delay_ledgers);
    }

    pub fn version() -> u32 {
        3
    }

    // ---------------------------------------------------------------- getters

    pub fn admin(env: Env) -> Address {
        env.storage().instance().get(&DataKey::Admin).unwrap()
    }

    pub fn attesters(env: Env) -> Vec<Address> {
        Self::attester_set(&env)
    }

    pub fn guardians(env: Env) -> Vec<Address> {
        Self::guardian_set(&env)
    }

    pub fn rotation_delay(env: Env) -> u32 {
        env.storage()
            .instance()
            .get(&DataKey::RotationDelay)
            .unwrap()
    }

    pub fn pending_rotation(env: Env) -> Option<RotationRequest> {
        env.storage().instance().get(&DataKey::PendingRotation)
    }

    /// Full receipt list for a pair (failed and passing, history order).
    pub fn receipts(env: Env, contract_id: Address, wasm_hash: BytesN<32>) -> Vec<Receipt> {
        Self::load_receipts(&env, &contract_id, &wasm_hash)
    }

    /// Paginated receipt getter: up to `len` receipts starting at `start`.
    pub fn receipts_page(
        env: Env,
        contract_id: Address,
        wasm_hash: BytesN<32>,
        start: u32,
        len: u32,
    ) -> Vec<Receipt> {
        let all = Self::load_receipts(&env, &contract_id, &wasm_hash);
        let mut out = Vec::new(&env);
        let total = all.len();
        if start >= total || len == 0 {
            return out;
        }
        let end = start.saturating_add(len).min(total);
        let mut i = start;
        while i < end {
            out.push_back(all.get(i).unwrap());
            i += 1;
        }
        out
    }

    /// Total receipts recorded for a pair (history; not filtered by the
    /// current allowlist).
    pub fn receipt_count(env: Env, contract_id: Address, wasm_hash: BytesN<32>) -> u32 {
        Self::load_receipts(&env, &contract_id, &wasm_hash).len()
    }

    // ------------------------------------------------- compatibility shims (D1)

    /// Deprecated 6-arg shim for the frozen `guard 3.0.0` CLI: the supplied
    /// `admin_id` is verified against the bound admin pulled from
    /// `<contract_id>.admin()` and the call aborts on mismatch.
    pub fn attest(
        env: Env,
        attester: Address,
        contract_id: Address,
        wasm_hash: BytesN<32>,
        pass: bool,
        tool_version: String,
        admin_id: Address,
    ) -> u32 {
        let bound = Self::pull_bound_admin(&env, &contract_id);
        assert!(
            admin_id == bound,
            "admin_id does not match the contract's bound admin"
        );
        Self::attest_inner(
            &env,
            attester,
            contract_id,
            wasm_hash,
            pass,
            tool_version,
            bound,
        )
    }

    /// v3 no-admin attestation entrypoint.
    pub fn attest_bound(
        env: Env,
        attester: Address,
        contract_id: Address,
        wasm_hash: BytesN<32>,
        pass: bool,
        tool_version: String,
    ) -> u32 {
        let bound = Self::pull_bound_admin(&env, &contract_id);
        Self::attest_inner(
            &env,
            attester,
            contract_id,
            wasm_hash,
            pass,
            tool_version,
            bound,
        )
    }

    /// Deprecated 4-arg shim for the frozen guarded wasm and old readers.
    pub fn passing_count(
        env: Env,
        contract_id: Address,
        wasm_hash: BytesN<32>,
        admin_id: Address,
    ) -> u32 {
        let bound = Self::pull_bound_admin(&env, &contract_id);
        assert!(
            admin_id == bound,
            "admin_id does not match the contract's bound admin"
        );
        Self::passing_count_inner(&env, &contract_id, &wasm_hash, &bound)
    }

    /// v3 no-admin passing-count entrypoint.
    pub fn passing_count_bound(env: Env, contract_id: Address, wasm_hash: BytesN<32>) -> u32 {
        let bound = Self::pull_bound_admin(&env, &contract_id);
        Self::passing_count_inner(&env, &contract_id, &wasm_hash, &bound)
    }

    /// Deprecated 5-arg shim for the frozen guarded wasm.
    pub fn upgrade_allowed(
        env: Env,
        contract_id: Address,
        wasm_hash: BytesN<32>,
        admin_id: Address,
        min_quorum: u32,
    ) -> (bool, u32) {
        let bound = Self::pull_bound_admin(&env, &contract_id);
        assert!(
            admin_id == bound,
            "admin_id does not match the contract's bound admin"
        );
        Self::upgrade_allowed_inner(&env, contract_id, wasm_hash, min_quorum, bound)
    }

    /// v3 no-admin gate check; reads `admin()` from the guarded contract at check time.
    /// Used by external callers when the guarded contract cannot pass its admin.
    pub fn upgrade_allowed_bound(
        env: Env,
        contract_id: Address,
        wasm_hash: BytesN<32>,
        min_quorum: u32,
    ) -> (bool, u32) {
        let bound = Self::pull_bound_admin(&env, &contract_id);
        Self::upgrade_allowed_inner(&env, contract_id, wasm_hash, min_quorum, bound)
    }

    /// v3 gate check that accepts the admin as a parameter, avoiding re-entry
    /// when called during `guarded-v2.upgrade()`. The guarded contract passes
    /// its stored admin to this function, which is used instead of pulling it
    /// via a cross-contract call that would hit Soroban's re-entry guard.
    pub fn upgrade_allowed_for(
        env: Env,
        contract_id: Address,
        wasm_hash: BytesN<32>,
        admin_id: Address,
        min_quorum: u32,
    ) -> (bool, u32) {
        Self::upgrade_allowed_inner(&env, contract_id, wasm_hash, min_quorum, admin_id)
    }

    // ----------------------------------------------------------- D2 receipt ops

    /// Explicitly withdraw the caller's own failed receipt for a pair.
    pub fn retract_failed(
        env: Env,
        attester: Address,
        contract_id: Address,
        wasm_hash: BytesN<32>,
    ) -> u32 {
        attester.require_auth();
        let mut list = Self::load_receipts(&env, &contract_id, &wasm_hash);
        let mut found: Option<u32> = None;
        let mut i = 0u32;
        while i < list.len() {
            let r = list.get(i).unwrap();
            if r.attester == attester {
                assert!(!r.pass, "passing receipt is immutable");
                found = Some(i);
                break;
            }
            i += 1;
        }
        let idx = found.expect("no failed receipt for attester");
        list.remove(idx);
        let remaining = list.len();
        Self::save_receipts(&env, &contract_id, &wasm_hash, &list);
        Self::emit(
            &env,
            "FailedReceiptRetracted",
            (contract_id, wasm_hash, attester),
        );
        remaining
    }

    // ------------------------------------------------------- D3 guardian rotation

    /// Propose replacing the attester set. Proposer must be one allowlisted
    /// attester or one current guardian. A pending proposal that already has
    /// an approval from anyone other than its proposer cannot be replaced.
    pub fn propose_rotation(
        env: Env,
        proposer: Address,
        new_a1: Address,
        new_a2: Address,
        new_a3: Address,
    ) -> RotationRequest {
        let is_attester = Self::allowlisted(&env, &proposer);
        let is_guardian = Self::is_guardian(&env, &proposer);
        assert!(
            is_attester || is_guardian,
            "proposer not an allowlisted attester or guardian"
        );
        proposer.require_auth();
        Self::validate_new_set(&env, &new_a1, &new_a2, &new_a3);

        if let Some(pending) = env
            .storage()
            .instance()
            .get::<_, RotationRequest>(&DataKey::PendingRotation)
        {
            let mut non_proposer_approval = false;
            for a in pending.approvals.iter() {
                if a != pending.proposer {
                    non_proposer_approval = true;
                }
            }
            assert!(
                !non_proposer_approval,
                "pending rotation has a non-proposer approval and cannot be replaced"
            );
        }

        let mut approvals = Vec::new(&env);
        if is_guardian {
            approvals.push_back(proposer.clone());
        }
        let proposed_ledger = env.ledger().sequence();
        let req = RotationRequest {
            new_a1,
            new_a2,
            new_a3,
            approvals,
            proposed_ledger,
            proposer: proposer.clone(),
        };
        env.storage()
            .instance()
            .set(&DataKey::PendingRotation, &req);
        Self::emit(
            &env,
            "RotationProposed",
            (
                req.new_a1.clone(),
                req.new_a2.clone(),
                req.new_a3.clone(),
                proposer,
                proposed_ledger,
            ),
        );
        req
    }

    /// Approve the pending rotation. Only current guardians count; a guardian
    /// cannot approve twice.
    pub fn approve_rotation(env: Env, approver: Address) -> u32 {
        assert!(
            Self::is_guardian(&env, &approver),
            "approver not a guardian"
        );
        approver.require_auth();
        let mut req: RotationRequest = env
            .storage()
            .instance()
            .get(&DataKey::PendingRotation)
            .expect("no pending rotation");
        for a in req.approvals.iter() {
            assert!(a != approver, "duplicate approval by same guardian");
        }
        req.approvals.push_back(approver.clone());
        let count = req.approvals.len();
        env.storage()
            .instance()
            .set(&DataKey::PendingRotation, &req);
        Self::emit(&env, "RotationApproved", (approver, count));
        count
    }

    /// Apply the pending rotation after the delay. Caller must be a current
    /// guardian; approvals are re-counted against current guardians (>= 2).
    pub fn apply_rotation(env: Env, caller: Address) {
        assert!(Self::is_guardian(&env, &caller), "caller not a guardian");
        caller.require_auth();
        let req: RotationRequest = env
            .storage()
            .instance()
            .get(&DataKey::PendingRotation)
            .expect("no pending rotation");

        let mut distinct = 0u32;
        for a in req.approvals.iter() {
            if Self::is_guardian(&env, &a) {
                distinct += 1;
            }
        }
        assert!(
            distinct >= MIN_ROTATION_APPROVALS,
            "rotation needs at least 2 guardian approvals"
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

        Self::validate_new_set(&env, &req.new_a1, &req.new_a2, &req.new_a3);

        let old = Self::attester_set(&env);
        let (old1, old2, old3) = (
            old.get(0).unwrap(),
            old.get(1).unwrap(),
            old.get(2).unwrap(),
        );
        let s = env.storage().instance();
        s.set(&DataKey::Attester1, &req.new_a1);
        s.set(&DataKey::Attester2, &req.new_a2);
        s.set(&DataKey::Attester3, &req.new_a3);
        s.remove(&DataKey::PendingRotation);
        Self::emit(
            &env,
            "RotationApplied",
            (
                old1,
                old2,
                old3,
                req.new_a1.clone(),
                req.new_a2.clone(),
                req.new_a3.clone(),
            ),
        );
    }

    // ---------------------------------------------------------------- internals

    #[allow(deprecated)]
    fn emit(env: &Env, name: &str, data: impl IntoVal<Env, Val>) {
        env.events().publish((Symbol::new(env, name),), data);
    }

    fn attester_set(env: &Env) -> Vec<Address> {
        let keys = [DataKey::Attester1, DataKey::Attester2, DataKey::Attester3];
        let mut out = Vec::new(env);
        for key in keys.iter() {
            if let Some(a) = env.storage().instance().get::<_, Address>(key) {
                out.push_back(a);
            }
        }
        out
    }

    fn guardian_set(env: &Env) -> Vec<Address> {
        let keys = [DataKey::Guardian1, DataKey::Guardian2, DataKey::Guardian3];
        let mut out = Vec::new(env);
        for key in keys.iter() {
            if let Some(a) = env.storage().instance().get::<_, Address>(key) {
                out.push_back(a);
            }
        }
        out
    }

    fn allowlisted(env: &Env, a: &Address) -> bool {
        Self::attester_set(env).iter().any(|x: Address| &x == a)
    }

    fn is_guardian(env: &Env, a: &Address) -> bool {
        Self::guardian_set(env).iter().any(|x: Address| &x == a)
    }

    fn validate_new_set(env: &Env, n1: &Address, n2: &Address, n3: &Address) {
        assert!(
            n1 != n2 && n2 != n3 && n1 != n3,
            "new attesters must be distinct"
        );
        let admin: Address = env.storage().instance().get(&DataKey::Admin).unwrap();
        assert!(
            n1 != &admin && n2 != &admin && n3 != &admin,
            "the guarded contract's admin cannot become an attester"
        );
        for g in Self::guardian_set(env).iter() {
            assert!(
                n1 != &g && n2 != &g && n3 != &g,
                "a guardian cannot become an attester"
            );
        }
    }

    fn receipt_key(contract_id: &Address, wasm_hash: &BytesN<32>) -> DataKey {
        DataKey::Receipts(contract_id.clone(), wasm_hash.clone())
    }

    fn load_receipts(env: &Env, contract_id: &Address, wasm_hash: &BytesN<32>) -> Vec<Receipt> {
        env.storage()
            .persistent()
            .get(&Self::receipt_key(contract_id, wasm_hash))
            .unwrap_or_else(|| Vec::new(env))
    }

    fn save_receipts(
        env: &Env,
        contract_id: &Address,
        wasm_hash: &BytesN<32>,
        list: &Vec<Receipt>,
    ) {
        let key = Self::receipt_key(contract_id, wasm_hash);
        if list.is_empty() {
            env.storage().persistent().remove(&key);
        } else {
            env.storage().persistent().set(&key, list);
            env.storage().persistent().extend_ttl(
                &key,
                RECEIPT_TTL_THRESHOLD,
                RECEIPT_TTL_EXTEND_TO,
            );
        }
    }

    /// D1 option A: read `<contract_id>.admin()` from the guarded contract.
    /// Fails closed when the target has no `admin()` export.
    fn pull_bound_admin(env: &Env, contract_id: &Address) -> Address {
        let args: Vec<Val> = Vec::new(env);
        env.invoke_contract::<Address>(contract_id, &Symbol::new(env, "admin"), args)
    }

    fn is_admin(env: &Env, a: &Address, pulled: &Address) -> bool {
        let stored: Address = env.storage().instance().get(&DataKey::Admin).unwrap();
        a == pulled || &stored == a
    }

    /// Number of receipts with `pass=true` from currently allowlisted
    /// non-admin attesters. This is the only quantity the MAX_ATTESTERS cap
    /// applies to (D2).
    fn valid_passing_count(env: &Env, list: &Vec<Receipt>, pulled: &Address) -> u32 {
        let mut count = 0u32;
        for r in list.iter() {
            if r.pass
                && !Self::is_admin(env, &r.attester, pulled)
                && Self::allowlisted(env, &r.attester)
            {
                count += 1;
            }
        }
        count
    }

    fn attest_inner(
        env: &Env,
        attester: Address,
        contract_id: Address,
        wasm_hash: BytesN<32>,
        pass: bool,
        tool_version: String,
        pulled_admin: Address,
    ) -> u32 {
        assert!(
            Self::allowlisted(env, &attester),
            "attester not on allowlist"
        );
        assert!(
            !Self::is_admin(env, &attester, &pulled_admin),
            "self-attestation rejected"
        );
        attester.require_auth();

        let mut list = Self::load_receipts(env, &contract_id, &wasm_hash);
        let ledger = env.ledger().sequence();
        let mut existing: Option<u32> = None;
        let mut i = 0u32;
        while i < list.len() {
            if list.get(i).unwrap().attester == attester {
                existing = Some(i);
                break;
            }
            i += 1;
        }

        match existing {
            Some(idx) => {
                let prior = list.get(idx).unwrap();
                assert!(!prior.pass, "passing receipt is immutable");
                if pass {
                    let valid = Self::valid_passing_count(env, &list, &pulled_admin);
                    assert!(valid < MAX_ATTESTERS, "attestation list full");
                }
                let receipt = Receipt {
                    attester: attester.clone(),
                    pass,
                    tool_version: tool_version.clone(),
                    ledger,
                };
                list.set(idx, receipt);
                Self::save_receipts(env, &contract_id, &wasm_hash, &list);
                Self::emit(
                    env,
                    "FailedReceiptReplaced",
                    (
                        contract_id.clone(),
                        wasm_hash.clone(),
                        attester.clone(),
                        pass,
                        tool_version.clone(),
                        ledger,
                    ),
                );
            }
            None => {
                if pass {
                    let valid = Self::valid_passing_count(env, &list, &pulled_admin);
                    assert!(valid < MAX_ATTESTERS, "attestation list full");
                }
                list.push_back(Receipt {
                    attester: attester.clone(),
                    pass,
                    tool_version: tool_version.clone(),
                    ledger,
                });
                Self::save_receipts(env, &contract_id, &wasm_hash, &list);
            }
        }

        Self::emit(
            env,
            "Attested",
            (
                contract_id.clone(),
                wasm_hash.clone(),
                attester,
                pass,
                tool_version,
                ledger,
            ),
        );

        Self::passing_count_inner(env, &contract_id, &wasm_hash, &pulled_admin)
    }

    fn passing_count_inner(
        env: &Env,
        contract_id: &Address,
        wasm_hash: &BytesN<32>,
        pulled_admin: &Address,
    ) -> u32 {
        let list = Self::load_receipts(env, contract_id, wasm_hash);
        let mut count = 0u32;
        for r in list.iter() {
            if r.pass
                && !Self::is_admin(env, &r.attester, pulled_admin)
                && Self::allowlisted(env, &r.attester)
            {
                count += 1;
            }
        }
        count
    }

    fn upgrade_allowed_inner(
        env: &Env,
        contract_id: Address,
        wasm_hash: BytesN<32>,
        min_quorum: u32,
        pulled_admin: Address,
    ) -> (bool, u32) {
        assert!((1..=MAX_ATTESTERS).contains(&min_quorum), "bad quorum");
        let list = Self::load_receipts(env, &contract_id, &wasm_hash);
        let mut passing = 0u32;
        let mut quorum_ledger = 0u32;
        for r in list.iter() {
            if r.pass
                && !Self::is_admin(env, &r.attester, &pulled_admin)
                && Self::allowlisted(env, &r.attester)
            {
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
        Self::emit(
            env,
            "UpgradeAllowed",
            (contract_id.clone(), wasm_hash.clone(), quorum_ledger),
        );
        (true, quorum_ledger)
    }
}

#[cfg(test)]
mod test;

use super::*;
use soroban_sdk::{
    contract, contractimpl, contracttype,
    testutils::{Address as _, Ledger as _},
    Address, Bytes, BytesN, Env,
};

fn hash(env: &Env, byte: u8) -> BytesN<32> {
    BytesN::from_array(env, &[byte; 32])
}

/// Upload a real contract wasm (the committed candidate artifact) so the
/// host accepts it as an upgrade target; the frozen prebuilt artifacts are
/// only read here, never modified.
fn upload_candidate(env: &Env) -> BytesN<32> {
    const CANDIDATE_WASM: &[u8] = include_bytes!("../../prebuilt/candidate.wasm");
    env.deployer()
        .upload_contract_wasm(Bytes::from_slice(env, CANDIDATE_WASM))
}

#[contracttype]
#[derive(Clone)]
enum RegKey {
    Allowed,
    QuorumLedger,
    LastContract,
    LastAdmin,
    LastHash,
    LastMinQuorum,
    Calls,
}

/// Stand-in for the hardened registry's gate entrypoint. The real registry's
/// quorum accounting is covered by `registry-hardened`'s own tests; these
/// tests pin the guarded-v2 side of the wire: the function name, argument
/// order/types, the admin auth gate, the returned `(allowed, quorum_ledger)`
/// contract, and the review-delay arithmetic.
#[contract]
pub struct MockRegistry;

#[contractimpl]
impl MockRegistry {
    pub fn set_result(env: Env, allowed: bool, quorum_ledger: u32) {
        let s = env.storage().instance();
        s.set(&RegKey::Allowed, &allowed);
        s.set(&RegKey::QuorumLedger, &quorum_ledger);
    }

    pub fn upgrade_allowed_for(
        env: Env,
        contract_id: Address,
        wasm_hash: BytesN<32>,
        admin_id: Address,
        min_quorum: u32,
    ) -> (bool, u32) {
        let s = env.storage().instance();
        let calls: u32 = s.get(&RegKey::Calls).unwrap_or(0);
        s.set(&RegKey::Calls, &(calls + 1));
        s.set(&RegKey::LastContract, &contract_id);
        s.set(&RegKey::LastAdmin, &admin_id);
        s.set(&RegKey::LastHash, &wasm_hash);
        s.set(&RegKey::LastMinQuorum, &min_quorum);
        let allowed: bool = s.get(&RegKey::Allowed).unwrap_or(false);
        let quorum_ledger: u32 = s.get(&RegKey::QuorumLedger).unwrap_or(0);
        (allowed, quorum_ledger)
    }

    pub fn last_call(env: Env) -> (Address, Address, BytesN<32>, u32, u32) {
        let s = env.storage().instance();
        (
            s.get(&RegKey::LastContract).unwrap(),
            s.get(&RegKey::LastAdmin).unwrap(),
            s.get(&RegKey::LastHash).unwrap(),
            s.get(&RegKey::LastMinQuorum).unwrap(),
            s.get(&RegKey::Calls).unwrap_or(0),
        )
    }
}

struct Gate {
    env: Env,
    registry: MockRegistryClient<'static>,
    guarded_id: Address,
    guarded: GuardedV2Client<'static>,
    new_hash: BytesN<32>,
}

fn gate(env: Env) -> Gate {
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let registry_id = env.register(MockRegistry, ());
    let registry = MockRegistryClient::new(&env, &registry_id);
    let guarded_id = env.register(GuardedV2, (&admin, &registry_id, 5u32, 2u32));
    let guarded = GuardedV2Client::new(&env, &guarded_id);
    let new_hash = upload_candidate(&env);
    Gate {
        env,
        registry,
        guarded_id,
        guarded,
        new_hash,
    }
}

#[test]
fn constructor_stores_policy_and_version_is_two() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let registry = Address::generate(&env);
    let id = env.register(GuardedV2, (&admin, &registry, 5u32, 2u32));
    let client = GuardedV2Client::new(&env, &id);
    assert_eq!(client.version(), 2);
    assert_eq!(client.admin(), admin);
    assert_eq!(client.registry(), registry);
    assert_eq!(client.delay_ledgers(), 5);
    assert_eq!(client.min_quorum(), 2);
}

#[test]
#[should_panic(expected = "delay_ledgers must be >= 1")]
fn constructor_rejects_zero_delay() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let registry = Address::generate(&env);
    env.register(GuardedV2, (&admin, &registry, 0u32, 2u32));
}

#[test]
#[should_panic(expected = "min_quorum must be between 1 and 3")]
fn constructor_rejects_zero_quorum() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let registry = Address::generate(&env);
    env.register(GuardedV2, (&admin, &registry, 5u32, 0u32));
}

#[test]
#[should_panic(expected = "min_quorum must be between 1 and 3")]
fn constructor_rejects_quorum_above_three() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let registry = Address::generate(&env);
    env.register(GuardedV2, (&admin, &registry, 5u32, 4u32));
}

#[test]
fn constructor_accepts_boundary_quorums_and_production_delay() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let registry = Address::generate(&env);
    let id1 = env.register(GuardedV2, (&admin, &registry, 17_280u32, 1u32));
    assert_eq!(GuardedV2Client::new(&env, &id1).min_quorum(), 1);
    assert_eq!(GuardedV2Client::new(&env, &id1).delay_ledgers(), 17_280);
    let id3 = env.register(GuardedV2, (&admin, &registry, 1u32, 3u32));
    assert_eq!(GuardedV2Client::new(&env, &id3).min_quorum(), 3);
}

#[test]
#[should_panic]
fn upgrade_requires_admin_auth() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let registry_id = env.register(MockRegistry, ());
    let registry = MockRegistryClient::new(&env, &registry_id);
    registry.set_result(&true, &0u32);
    let (admin, registry_id) = (admin, registry_id);
    let (guarded_id, new_hash) = {
        let id = env.register(GuardedV2, (&admin, &registry_id, 5u32, 2u32));
        let h = upload_candidate(&env);
        (id, h)
    };
    let guarded = GuardedV2Client::new(&env, &guarded_id);
    env.mock_auths(&[]);
    guarded.upgrade(&new_hash);
}

#[test]
#[should_panic(expected = "no passing attestation quorum")]
fn end_to_end_unattested_upgrade_is_refused() {
    let g = gate(Env::default());
    g.guarded.upgrade(&g.new_hash);
}

#[test]
#[should_panic(expected = "review delay not elapsed")]
fn end_to_end_allowed_but_before_delay_is_refused() {
    let g = gate(Env::default());
    g.registry.set_result(&true, &20u32);
    g.env.ledger().with_mut(|l| l.sequence_number = 24);
    g.guarded.upgrade(&g.new_hash);
}

#[test]
fn end_to_end_allowed_at_exact_delay_boundary_upgrades_and_passes_bound_args() {
    let g = gate(Env::default());
    g.registry.set_result(&true, &20u32);
    g.env.ledger().with_mut(|l| l.sequence_number = 25);
    g.guarded.upgrade(&g.new_hash);
    let (contract_id, admin_id, wasm_hash, min_quorum, calls) = g.registry.last_call();
    assert_eq!(contract_id, g.guarded_id);
    assert_eq!(admin_id, g.guarded.admin());
    assert_eq!(wasm_hash, g.new_hash);
    assert_eq!(min_quorum, 2);
    assert_eq!(calls, 1);
}

#[test]
fn upgrade_passes_configured_min_quorum_three() {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let registry_id = env.register(MockRegistry, ());
    let registry = MockRegistryClient::new(&env, &registry_id);
    registry.set_result(&true, &0u32);
    let id = env.register(GuardedV2, (&admin, &registry_id, 1u32, 3u32));
    let client = GuardedV2Client::new(&env, &id);
    let new_hash = upload_candidate(&env);
    env.ledger().with_mut(|l| l.sequence_number = 1);
    client.upgrade(&new_hash);
    let (contract_id, admin_id, wasm_hash, min_quorum, calls) = registry.last_call();
    assert_eq!(contract_id, id);
    assert_eq!(admin_id, admin);
    assert_eq!(wasm_hash, new_hash);
    assert_eq!(min_quorum, 3);
    assert_eq!(calls, 1);
    assert_eq!(client.admin(), admin);
}

#[test]
#[should_panic]
fn upgrade_with_unreachable_registry_fails_closed() {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let registry = Address::generate(&env);
    let id = env.register(GuardedV2, (&admin, &registry, 5u32, 2u32));
    let client = GuardedV2Client::new(&env, &id);
    client.upgrade(&hash(&env, 9));
}

# E5 research — deeper wasm / storage-layout analysis (2026-12-21)

Post-v1 E5 research item. Every output below was produced by running the
`guard` binary from this repo (`guard 0.1.0`, `cargo run -q -p guard -- ...`)
on 2026-12-21. The decoder lives in `crates/guard/src/wasm.rs`.

## 1. Question and short answer

**Question:** can `guard` recover a contract's storage layout from its compiled
wasm?

**Short answer: no.** What *is* recoverable from the compiled wasm — and what
`guard wasm inspect` decodes — is the contract's **exported interface** (the
`contractspecv0` custom section: functions, public structs/unions/enums/error
enums/events, and doc strings) plus **build metadata** (`contractmetav0`,
`contractenvmetav0`). What is **not** recoverable is the contract's internal
storage layout: the `DataKey` enum, the order and discriminants of its
variants, and the value types stored under each key.

| Recoverable from wasm | Not recoverable from wasm |
| --- | --- |
| Exported function names, argument names/types, return types, doc strings (`contractspecv0`) | The internal `DataKey` enum and its variant list |
| Public UDTs reachable from exported functions: structs (fields, alphabetised), unions, enums, error enums | Variant order / discriminants of `DataKey` |
| Public events (prefix topics, params, data format) | Which value type (`u32`, `Address`, `Receipt`, ...) is stored under each key |
| `contractmetav0` metadata (`rsver`, `rssdkver`, `cliver`, ...) and `contractenvmetav0` (protocol, pre-release) | Anything not reachable from an exported function |
| Pooled data-section literals, as *heuristic* name fragments only | Field/type layout of values as stored by the host |

No capability beyond this is claimed. The `guard scan` source-level check
(`storage-key-drift`) remains the reliable way to detect storage-key changes
when source is available.

## 2. What the compiled wasm actually contains (verified)

### 2.1 Decoder

`guard wasm inspect` parses the standard wasm binary container (magic `\0asm`,
version 1), reads the three Soroban custom sections (`contractspecv0`,
`contractmetav0`, `contractenvmetav0`) and scans data-section payloads
(section id 11) for string runs. The XDR wire shapes it decodes by hand match
the Soroban XDR definitions (`SCSpecEntryKind`, `SCSpecType`, `SCSpecEventV0`,
`SCMetaEntry`, `SCEnvMetaEntry`). The guard crate has **no** `stellar-xdr`
dependency (`crates/guard/Cargo.toml`; the crate decodes the XDR manually);
`stellar-xdr 28.0.0` is present in `Cargo.lock` only as a transitive dependency
of the contract crates. There is no `src/generated/` module in the guard crate.

### 2.2 Shipped artifacts

All four prebuilt wasms decode with the same environment metadata
(`contractenvmetav0`: protocol `29`, pre-release `0`) and the same build
metadata (`contractmetav0`):

- `rsver=1.100.1`
- `rssdkver=29.0.1#e1671a0cb58d4b8c0bb8de115caf080ca01676e8`
- `rssdk_spec_shaking=2`
- `cliver=30.1.0#91ab0ef30cfe5c01264433970f496d54fac70b7a`

| File | Bytes | SHA-256 | Decoded public interface |
| --- | ---: | --- | --- |
| `contracts/prebuilt/guarded.wasm` | 2587 | `368da719611f656639bcd9d95c79ea72bbc2cff5681fc28197380995c4c62b78` | 6 functions; no structs, unions, enums, error enums or events |
| `contracts/prebuilt/candidate.wasm` | 2471 | `69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51` | Same 6 function signatures as `guarded.wasm`; only the `upgrade` doc string differs |
| `contracts/prebuilt/registry.wasm` | 4332 | `7543179791247f6a29408a26a86bde6f906de6a8cfb7c18329a7ef7597301162` | 5 functions; no public types or events |
| `contracts/prebuilt/registry-timelock.wasm` | 9132 | `c34acd355945c5ebf9524b6dee6632339f6593b9f8b341c351f1e6f0cd2ab1ef` | 11 functions + 1 public struct; no events |

**`guarded.wasm` functions (6):**

```text
__constructor(admin: Address, registry: Address, delay_ledgers: U32)
admin() -> Address
delay_ledgers() -> U32
registry() -> Address
upgrade(new_wasm_hash: BytesN<32>)
version() -> U32
```

**`candidate.wasm`:** the same 6 signatures. Verified by diff: doc-only changes
are not interface changes (`verdict=pass | changes=0`).

**`registry.wasm` functions (5):**

```text
__constructor(admin: Address, a1: Address, a2: Address, a3: Address)
attest(attester: Address, contract_id: Address, wasm_hash: BytesN<32>, pass: Bool, tool_version: String, admin_id: Address) -> U32
passing_count(contract_id: Address, wasm_hash: BytesN<32>, admin_id: Address) -> U32
receipt_count(contract_id: Address, wasm_hash: BytesN<32>) -> U32
upgrade_allowed(contract_id: Address, wasm_hash: BytesN<32>, admin_id: Address, min_quorum: U32) -> Tuple<Bool,U32>
```

**`registry-timelock.wasm` functions (11):** the 5 above plus

```text
apply_rotation(caller: Address, admin_id: Address)
approve_rotation(approver: Address, admin_id: Address) -> U32
attesters() -> Vec<Address>
pending_rotation() -> Option<Udt(RotationRequest)>
propose_rotation(proposer: Address, new_a1: Address, new_a2: Address, new_a3: Address, admin_id: Address) -> Udt(RotationRequest)
rotation_delay() -> U32
```

and one public struct (exported because a public function returns it):

```text
RotationRequest { approvals: Vec<Address>, new_a1: Address, new_a2: Address, new_a3: Address, proposed_ledger: U32 }
```

### 2.3 Real probe fixture (every spec entry kind)

`contracts/prebuilt/*.wasm` contain no events and no public enum/union/error
enum, so a dedicated fixture exercises those entry kinds:
`fixtures/wasm-spec-probe/probe.wasm` (2763 bytes, SHA-256
`c6555c011324338a3bab44a8cd0cfe68e665683f24cff04af17103b091747bfb`), a tiny
contract built from `fixtures/wasm-spec-probe/src/lib.rs` with stellar-cli
30.1.0 / soroban-sdk 29 (see the fixture's `README.md`). It is not a
production contract.

Decoded interface (verified output of `guard wasm inspect`):

```text
functions (5):
  check(ok: Bool) -> Result<U32,Udt(Fail)>
  choose(c: Udt(Choice)) -> Udt(Choice)
  emit(from: Address)
  mode() -> Udt(Mode)
  record(owner: Address) -> Udt(Record)
structs (1):
  Record { amount: I128, flags: U32, owner: Address }
unions (1):
  Choice [None, Single(U32), Pair(Address,I128)]
enums (1):
  Mode [Off=0, On=1]
error_enums (1):
  Fail [Denied=7]
events (1):
  Transfer prefix_topics=[transfer] params=[from: Address@topic, amount: I128@data] data_format=2
storage_key_candidates (heuristic names only, not a layout): Ec, None, Pair, Single, Sp, V1, amountflagsowner
```

One consequence is worth stating plainly: the source declares `Record`'s
fields in the order `owner, amount, flags`
(`fixtures/wasm-spec-probe/src/lib.rs`), but the spec emits them in
**alphabetical / canonical order** (`amount, flags, owner`). The spec does
**not** preserve source field order.

## 3. What is NOT recoverable: storage layout

### 3.1 The spec only exports types reachable from public functions

`contractspecv0` contains only what external callers can name. The contracts
declare their storage keys in an internal `DataKey` enum; that enum is not
referenced by any exported function signature, so it does not appear in the
spec of any of the four shipped wasms. A raw byte search confirms the literal
string `DataKey` is not present in **any** of the five wasms:

| File | Contains literal `DataKey`? |
| --- | --- |
| `guarded.wasm` | no |
| `candidate.wasm` | no |
| `registry.wasm` | no |
| `registry-timelock.wasm` | no |
| `probe.wasm` | no |

Variant names exist only inside pooled data-section string literals, where
the compiler places them with no stored boundaries between names.

### 3.2 Raw data-section observations

Each artifact has a single data segment (decoded with a read-only script over
the section-11 payload):

| File | Data payload | Segments | Segment size | Literal runs inside the segment |
| --- | ---: | ---: | ---: | --- |
| `guarded.wasm` | 58 bytes | 1 | 49 | `upgrade_allowedAdminRegistryDelayLedgersMinQuorum` |
| `registry.wasm` | 110 bytes | 1 | 101 | `AdminAttester1Attester2Attester3Receiptsattesterledgerpasstool_version` followed by pointer/length tables |
| `registry-timelock.wasm` | 235 bytes | 1 | 225 | `SpEcV1` markers, `happrovalsnew_a1new_a2new_a3proposed_ledger`, and `AdminAttester1Attester2Attester3ReceiptsRotationDelayPendingRotationattesterledgerpasstool_version` plus pointer tables |
| `probe.wasm` | 167 bytes | 1 | 157 | `SpEcV1`/`kSpEcV1` markers, `NoneSinglePair`, `amountflagsowner` |

Notes on what these bytes do and do not tell us:

- The variant names are concatenated in one unbroken run (for example
  `DelayLedgers` and `MinQuorum` in `guarded.wasm`) — the data section stores
  no boundaries.
- The tool extracts runs from the **whole** section payload, not just segment
  bodies, so a length/offset byte that happens to be an ASCII letter attaches
  to the front of a run. In `registry.wasm` the run shows a leading `e`
  (the 101-byte segment length byte `0x65`); in `registry-timelock.wasm` the
  approvals run shows a leading `h`; in `guarded.wasm` the 49-byte length
  `0x31` is a digit and is dropped because a run cannot start with a digit.
  These are artifacts of pooling, not identifier characters.
- Even where a name appears, **discriminants, ordering and value types are
  erased**: at runtime the host stores `ScVal` and the wasm carries no
  field/type layout for values.

### 3.3 Heuristic candidate names are hints, not a layout

`guard wasm inspect` reports `storage_key_candidates`, produced by splitting
pooled identifiers at lower→upper or digit→upper boundaries. This is a
heuristic and the outputs show it:

| File | `storage_key_candidates` (verbatim) | What is wrong with it |
| --- | --- | --- |
| `guarded.wasm` | `Admin, Delay, Ledgers, Min, Quorum, Registry, upgrade_allowed` | over-splits `DelayLedgers` and `MinQuorum`; includes the function-name fragment `upgrade_allowed` |
| `registry.wasm` | `Admin, Attester1, Attester2, Attester3, Receiptsattesterledgerpasstool_version` | the whole `Receipts`+`attester`+`ledger`+`pass`+`tool_version` stretch has no upper-case boundary, so it stays one merged token |
| `registry-timelock.wasm` | `Admin, Attester1, Attester2, Attester3, Delay, Ec, Pending, Receipts, Rotation, Rotationattesterledgerpasstool_version, Sp, V1, happrovalsnew_a1new_a2new_a3proposed_ledger` | `SpEcV1` (an SDK marker) splits into `Ec`/`Sp`/`V1`; `Rotation` is the first half of `RotationDelay`; `Rotationattesterledgerpasstool_version` merges the next `Rotation` with the lower-case runs; `happrovals…` leads with a stray pooled byte (`h`) |
| `probe.wasm` | `Ec, None, Pair, Single, Sp, V1, amountflagsowner` | `SpEcV1` noise; `amountflagsowner` is three field names concatenated; `None`/`Single`/`Pair` are union case names, not keys |

Therefore:

- candidate names are **search hints only** — they may contain fragments and
  noise, and are not guaranteed to be exact key names;
- a key that is absent from the candidates is **not** evidence that it does
  not exist (it may be merged into an unsplit run);
- candidates are **not** a layout: no discriminants, no order, no value types.

### 3.4 Exact-boundary recovery: what it would take, and why it is not done

Recovering exact names would require disassembling the code section to find
the (pointer, length) constants passed to symbol/string constructors and
matching them against data segments. That is not implemented. Even if it
were, it would recover **names only** — never the variant discriminants or
the stored value types. Storage-layout recovery from the sections currently
emitted by the compiler is therefore not feasible. When source is available,
`guard scan`'s `storage-key-drift` check (`crates/guard/src/scan.rs`) compares
the `DataKey` enum variant order at source level and remains the reliable
check.

## 4. What was implemented and verified (`guard wasm`)

### 4.1 `guard wasm inspect <wasm> [--format text|json] [--out <file>]`

- Decodes `contractspecv0` functions (arguments, outputs, docs), structs,
  unions, enums, error enums and events; `contractmetav0` metadata;
  `contractenvmetav0` protocol/pre-release. Reports `data_strings` (raw pooled
  runs) and heuristic `storage_key_candidates`.
- JSON output includes a fixed `limitations` list (`LIMITATIONS` in
  `wasm.rs`).
- `--format json` prints the record; `--out <file>` always writes the JSON
  record to the given path (and prints the text view unless `--format json`
  was selected).
- Exit codes: `0` on success; `2` on a controlled error (not a wasm binary,
  truncated section, unknown spec discriminant, missing `contractspecv0`).

### 4.2 `guard wasm diff <baseline.wasm> <candidate.wasm> [--format text|json] [--out <file>]`

Compares the exported public interface only. Doc strings are ignored, and
`__constructor` is ignored (constructor changes are not interface breakages,
consistent with `guard scan`). Verdict is `fail` (exit `1`) if any High
change exists, otherwise `pass` (exit `0`).

| Rule | Severity | When |
| --- | --- | --- |
| `wasm-entrypoint-removed` | High | A baseline exported function is absent from the candidate |
| `wasm-entrypoint-signature-changed` | High | Inputs (names/types) or outputs differ |
| `wasm-entrypoint-added` | Low | A candidate function is not in the baseline |
| `wasm-type-removed` | High | A baseline public type is absent from the candidate |
| `wasm-type-changed` | High | Type kind changed, struct fields changed (name/type/order), union cases changed, enum or error-enum reordered/removed/changed (non-append) |
| `wasm-type-extended` | Low | An enum or error enum appended new case(s) at the **end** only |
| `wasm-type-added` | Low | A candidate public type is not in the baseline |
| `wasm-event-removed` | High | A baseline event is absent from the candidate |
| `wasm-event-changed` | High | Event prefix topics, params or data format changed |
| `wasm-event-added` | Low | A candidate event is not in the baseline |

### 4.3 Real diff outputs on the shipped artifacts

`guard wasm diff contracts/prebuilt/guarded.wasm contracts/prebuilt/candidate.wasm`
→ `verdict=pass | changes=0` (exit 0): the doc-only change is interface-compatible.

`guard wasm diff contracts/prebuilt/registry.wasm contracts/prebuilt/registry-timelock.wasm`
→ `verdict=pass | changes=7` (exit 0): 6 Low `wasm-entrypoint-added`
(`apply_rotation`, `approve_rotation`, `attesters`, `pending_rotation`,
`propose_rotation`, `rotation_delay`) and 1 Low `wasm-type-added`
(`RotationRequest`).

Reverse direction
(`guard wasm diff contracts/prebuilt/registry-timelock.wasm contracts/prebuilt/registry.wasm`)
→ `verdict=fail | changes=7` (exit 1): 6 High `wasm-entrypoint-removed` for the
same functions and 1 High `wasm-type-removed` (`RotationRequest`).

### 4.4 Tests and toolchain state (2026-12-21)

- `crates/guard/src/wasm.rs` has 12 unit tests: shipped `guarded`/
  `registry-timelock` decode, guarded↔candidate doc-only diff, registry↔
  timelock in both directions, real probe fixture decode (enum/union/error/
  event), synthetic all-entry-kinds decode, removed/changed entry points,
  constructor ignored, enum append compatible vs reorder/removal fail,
  struct/event changes vs additions, malformed/stripped wasm controlled
  errors, candidate-splitting heuristic documented.
- `cargo test --workspace`: 54 tests, all passing — guard 28, guarded 2,
  registry 3, registry-timelock 21, candidate 0.
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- `cargo fmt --all -- --check`: clean.

## 5. Production readiness and non-claims

- **No storage-layout recovery.** The internal storage-key enum, its
  discriminants and its value types are not recovered from wasm; this research
  found no way to recover them from the emitted sections (section 3).
- **`storage_key_candidates` are heuristic only** — pooled literals
  over-split, merge, or carry stray length bytes; absence is not evidence of
  absence. They are search hints, not a layout.
- **Events:** none in the shipped contracts; event decoding is validated only
  through the probe fixture and synthetic tests.
- **No runtime verification:** `guard wasm` does not check runtime behaviour,
  authorisation, or storage-value compatibility.
- **Only the exported interface is compared:** internal functions, internal
  types and storage are outside scope.
- **Spec presence:** a wasm binary is not guaranteed to contain
  `contractspecv0`; a stripped build is a controlled error (exit 2), not a
  pass, and the tool cannot vouch for a wasm it cannot decode.

## 6. Reproduce it yourself

Run from `proofgate/`:

```powershell
cargo run -q -p guard -- wasm inspect contracts/prebuilt/guarded.wasm
cargo run -q -p guard -- wasm inspect fixtures/wasm-spec-probe/probe.wasm
cargo run -q -p guard -- wasm diff contracts/prebuilt/registry.wasm contracts/prebuilt/registry-timelock.wasm
cargo run -q -p guard -- wasm diff contracts/prebuilt/registry-timelock.wasm contracts/prebuilt/registry.wasm
cargo test -p guard
cargo test --workspace
```

Expected first command output (verbatim, exit 0):

```text
guard 0.1.0 | wasm inspect | sha256=368da719611f656639bcd9d95c79ea72bbc2cff5681fc28197380995c4c62b78 | 2587 bytes
env: protocol=29 pre_release=0
metadata: cliver=30.1.0#91ab0ef30cfe5c01264433970f496d54fac70b7a, rssdk_spec_shaking=2, rssdkver=29.0.1#e1671a0cb58d4b8c0bb8de115caf080ca01676e8, rsver=1.100.1
functions (6):
  __constructor(admin: Address, registry: Address, delay_ledgers: U32)
  admin() -> Address
  delay_ledgers() -> U32
  registry() -> Address
  upgrade(new_wasm_hash: BytesN<32>)
  version() -> U32
storage_key_candidates (heuristic names only, not a layout): Admin, Delay, Ledgers, Min, Quorum, Registry, upgrade_allowed
```

To confirm the negative result yourself: search the wasm bytes for `DataKey`
(not found in any of the five files), and `--format json` prints `data_strings`
showing the single pooled run in `guarded.wasm`
(`upgrade_allowedAdminRegistryDelayLedgersMinQuorum`).

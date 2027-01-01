# Design: scanner v4 — AST-based analysis pass (`syn`), G3 / G13 precision wave

Status: **PARTIALLY SHIPPED — the pragmatic G13 subset landed in `4903ee7` (2026-12-29)
and the G13 next wave (impl-block-aware pairing, crate-scoped move resolution,
`#[contractimpl]` entrypoint gating) landed in `55635d6` (2026-12-29); the `syn`
AST pass itself remains PLANNED.** Design date: 2026-12-29. This is the
code-level plan for replacing the shipped heuristic source parser with a
real-AST pass (ROADMAP items **G3** — AST/module-path/path-sensitive
analysis — and **G13** — the corpus-proven precision defects). Shipped on `main`
in `4903ee7` and `55635d6` (unreleased; `guard 3.0.0` stays the released tool and
the v3.0.0 release assets, prebuilt binaries and frozen corpus evidence stay
frozen): literal-aware `sanitise` and `fuzz`/`benches` exclusion (`4903ee7`);
unchanged-file scoping, impl-block-aware function pairing, crate-scoped
same-signature move resolution with a whole-tree fallback for crate renames, and
`#[contractimpl]` entrypoint gating (`55635d6`; all text-based, no `syn`).
[crates/guard/src/wasm.rs](../../crates/guard/src/wasm.rs) is unchanged. Corpus
effect: v4 rerun ([real-scans-v4.md](../field-reports/real-scans-v4.md)) 242 → 95
findings, 21 TP / 74 FP, 156 → 0 control findings; v5 rerun
([real-scans-v5.md](../field-reports/real-scans-v5.md)) 95 → 26 findings,
**26 TP / 0 FP**, 0 control findings — all v4 FPs gone, the 2 Reflector false
negatives restored, and the Blend / soroban-example-dapp / soroswap trait-impl
entrypoints now reported at their real locations. Still PLANNED: the `syn` AST
pass, module-path / `pub use` resolution, per-file parse recovery (QuickLendX
still exits 2 on genuinely malformed source), path-sensitive `require_auth`,
wasm storage-key diff, and the `parse_warnings` schema/version bump. Line numbers
cite the files as of the design date and may have shifted with the shipped
subset.

Evidence base: the G4 corpus scan
([docs/field-reports/real-scans-v3.md](../field-reports/real-scans-v3.md),
raw output in
[real-scans-v3-results.json](../field-reports/real-scans-v3-results.json)) —
20 pinned public Soroban repo pairs, 242 findings, **21 TP / 221 FP
(91.3% FP)**, of which 156 findings reproduce on base-vs-base *control* scans
(§6). The threat model's scanner blind-spot row is
[docs/threat-model.md](../threat-model.md) §5 row 8.

## 1. What the shipped heuristic does today

`guard 3.0.0` reads Rust *source* as text. The exact mechanics, cited to
[crates/guard/src/scan.rs](../../crates/guard/src/scan.rs):

| Mechanism | Lines | Behaviour and proven defect |
| --- | --- | --- |
| `sanitise()` | 56–105 | Strips `//`, `/* */` comments and **double-quoted** string bodies (newlines kept). Does **not** understand char literals `'x'`, byte strings `b".."`, byte chars `b'{'` or raw strings `r".."` → `b'{'` in D-Indexer `tools/replay/src/decode.rs:176` is counted as an opening brace and **aborts the whole scan with exit 2, no partial report** (field report §8.5, repro §9.6). |
| `extract_functions()` | 529–584 | Text search for the substring `"fn "` (line 532); name = following alphanumeric run; `is_pub` guessed from the preceding token (lines 544–549); body found by brace counting (`braced_body` 109–134, `function_body` 139–160); params/return normalised by comma-splitting (393–527). `has_require_auth` / `has_update_current_contract` are plain substring tests on the body (lines 576–577). No impl-block, visibility- or crate-role awareness. |
| Baseline↔candidate pairing | 1019, 1043–1047 | Files matched by **exact relative path**; functions inside a file paired **by name only — the first same-named definition wins**. A private/trait-impl/helper `fn` sharing a name with a later `pub fn` produces phantom visibility/signature/type/auth findings: **154 of the 221 FPs** (OpenZeppelin 131, Meet-hybrid 8, blend 12, soroswap 3; all reproduce in control scans, §6). |
| `compute_auth_enforcing()` | 826–860 | Least fixpoint over a **whole-tree, name-keyed** map: a function is auth-enforcing if its body contains `require_auth` or calls a helper name for which *every* same-named definition in the tree is auth-enforcing. No module paths, no `pub use` resolution → **15 real-helper misattributions** (§7) and trait-impl entrypoints invisible (methods in `#[contractimpl] impl Trait for C` have no `pub` keyword; blend's real breaking change and soroban-example-dapp's removed entrypoints were **missed**, §8.1). |
| File discovery / test exclusion | 747–751, 753–798 | Only directories literally named `tests` and files named `tests.rs`/`test.rs` are skipped. `test/` (singular), `test-suites/`, `fuzz`, `benches`, `unused_files/`, CLI crates and examples are scanned as contract code → e.g. blend `test-suites/fuzz/lib.rs` (12 findings), soroswap `unused_files/helpers.rs` (3), Meet-hybrid `crates/cli` (8) (§8.3). |
| `upgrade-unprotected` | 922–1006 | Whole-tree heuristic: every `pub fn` whose body calls the wasm-upgrade API without a literal `require_auth` is flagged, **regardless of the diff and without caller context** → both corpus findings sit on files untouched by the pair and are false ("anyone could upgrade this contract" is untrue for both; §6, §8.6). |
| Move/rename tracking | none | File identity is the exact relative path; no rename/re-export tracking → **50 FPs**: OpenZeppelin's v0.9 governor module split (26 helpers re-exported with `pub use`) and Stellar-tradehub's `pulse_token/` → `stellar_trade_token/` crate rebrand (24), all reported as removed entrypoints (§6). |
| Storage rules | 1165–1223 | Storage enums recognised **only by the literal name `DataKey`** (line 1173); a real `#[contracttype]` storage-key enum named `VotesStorageKey` gets the medium `enum-variant-drift` wording instead of high `storage-key-drift`, and `#[contracterror]` enums get misleading "stored discriminants" messages (§8.7). |
| Deleted-file rule | 1020–1035 | Every `pub fn` in a deleted file is called a removed entrypoint, helpers included (§8.8). |

Arithmetic (field report §6): 154 same-name + 50 moved/renamed + 2
whole-tree-heuristic + 15 real-helper = **221 FP**; 21 TP. **No TP appears in
any control scan** — every control finding is a parser artifact.

## 2. What ships in the precision wave: the G13 pragmatic subset

Five changes, each mapped to a proven FP class, each with a regression test
built from the field report's own patterns (§2/§6/§7/§8; raw findings in
`real-scans-v3-results.json`). This subset is what the "scanner precision
wave" delivers; the full AST pass (section 3) is staged behind it.

1. **Literal-aware sanitise** (fixes the exit-2 class). Teach `sanitise()`
   char literals (`'\''`, `'\n'`), byte strings `b".."`, byte chars `b'{'`
   and raw strings `r".."`/`r#".."#` so brace counting never fires inside
   them. Plus **per-file error recovery**: an unparseable file (e.g.
   QuickLendX's malformed `bid.rs` at the pinned commit) is skipped with a
   recorded `parse_warnings` entry instead of aborting the repository — the
   report stays honest about partial coverage. Regression fixtures: the
   D-Indexer `b'{'` snippet (field report §9.6) and a malformed-file tree.
2. **Unchanged-file scoping** (fixes the 2 whole-tree FPs). Diff findings
   (`auth-removed`, `entrypoint-*`, enum/storage drift) are emitted only for
   files/functions present in the diff; whole-tree rules (`upgrade-unprotected`)
   either scope to changed files or label their findings `heuristic` /
   `context: unchanged` so a control scan produces nothing reportable.
3. **Context-aware pairing** (fixes the 154 same-name FPs). Pair functions by
   `(impl context, name)` instead of bare name: a `pub fn` in the baseline
   pairs with the `pub fn` in the *same impl block / same file position
   class* in the candidate, never with an unrelated same-named private
   helper. Entrypoint identity comes from `#[contractimpl]` /
   `#[contracttrait]` context (section 3.2), not from the `pub` keyword.
4. **Tree-wide move/rename resolution** (fixes the 50 moved/renamed FPs).
   Resolve `pub use` re-exports and track files across renames (OpenZeppelin
   governor split; tradehub crate rebrand) so re-exported/moved entrypoints
   pair instead of reporting `entrypoint-removed`.
5. **Fuzz/benches/test exclusion** (fixes the test-code FPs). Extend the
   skip list beyond `tests`/`tests.rs`/`test.rs` to `test/`, `test-suites/`,
   `fuzz`, `benches`, `examples`, `unused_files` and CLI-crate paths — or
   emit their findings labelled `test-context` and excluded from the verdict
   (decision: skip vs label, section 5).

**Verification gate (ROADMAP G13):** rerun
[scripts/corpus-scan-v3.py](../../scripts/corpus-scan-v3.py) on the **same 20
pinned pairs** (same refs, `--self-scan` controls) and compare against the
committed 21 TP / 221 FP baseline. Pass criteria: (a) the 154 same-name, 50
moved/renamed and 2 unchanged-file FPs are gone or correctly labelled;
(b) **all 21 baseline TPs remain findings** (no recall regression); (c) the 2
exit-2 parse failures become recorded warnings with partial reports, not
aborts; (d) raw output committed and the field report updated with the new
totals. FP reduction is a *hypothesis* until this rerun exists — no number
below is claimed as measured.

## 3. Full AST pass (G3): `syn`-based extraction

### 3.1 Dependency and parse layer

- Add `syn` (workspace dependency in [Cargo.toml](../../Cargo.toml), feature
  `full`, `parsing`, `extra-traits` as needed) to `crates/guard` only. The
  `guard` crate is a normal std binary; the `no_std` contract crates are
  untouched by this document.
- Parse every `.rs` file with `syn::parse_file`. Parse success/failure is
  per file: failures feed the `parse_warnings` path from subset item 1.
  `syn` natively accepts everything the hand parser rejected for the wrong
  reasons (`b'{'`, raw strings, complex generics); genuinely malformed Rust
  (QuickLendX) still fails, and is now a warning, not an abort.
- The extracted data keeps the existing `FnInfo` / `EnumInfo` shapes
  (scan.rs lines 21–44) where possible so the 10 rules, SARIF/report layers
  and fixtures keep working; new fields (impl path, module path, attribute
  paths) are additive.

### 3.2 Entrypoint identification and impl-block-aware pairing

- Build the item tree per file: modules → impl blocks → methods. A method is
  a **contract entrypoint** when it lives in an `impl` carrying
  `#[contractimpl]`, or implements a trait carrying `#[contracttrait]`, or is
  the `#[contractimpl]` contract struct's inherent methods. Trait-impl
  methods without `pub` (the §8.1 blind spot: blend `Backstop::initialize` /
  `Emitter::drop`, soroban-example-dapp `authorized`/`set_authorized`/
  `clawback`) become visible entrypoints.
- Pairing key baseline↔candidate: `(impl target path or module path, method
  name, arity)` — never a bare name. Free functions pair by
  `(module path, name)`. This kills the 154 same-name FPs by construction:
  OpenZeppelin `storage.rs`'s private `fn deposit` (line 83) can no longer
  pair with the public entrypoint of the same name.
- `entrypoint-removed` / `entrypoint-visibility-changed` / signature and type
  rules fire **only** on real entrypoints; plain `pub fn` helpers in scanned
  files are no longer equated with the contract ABI (fixes the 15
  misattributed real-helper findings, §7 — they become correctly-paired
  helper changes or nothing).

### 3.3 `pub use` / module-path resolution and rename tracking

- Build a module tree from file paths + `mod` declarations; index every item
  by canonical path (`crate::governor::propose`, …).
- Resolve `use` / `pub use` re-exports to canonical targets, so a moved
  function is found under its new path *and* under its old re-export path
  (OpenZeppelin governor split: 26 helpers).
- File/crate rename tracking: when a baseline file has no candidate counterpart,
  look for a candidate file whose entrypoint set matches by (name, arity,
  body-shape) before declaring removal (tradehub `pulse_token/` →
  `stellar_trade_token/`: 24 functions). A confident match pairs; an
  ambiguous one reports `entrypoint-removed` with a `rename-uncertain` label
  rather than silently passing.

### 3.4 Path-sensitive `require_auth`

- Replace the substring test (line 576) and the name-keyed fixpoint (lines
  830–860) with an AST walk: a definition is auth-enforcing when it contains
  a resolved `Address::require_auth` / `require_auth_for_args` method call,
  or calls a **resolved** helper (canonical path, §3.3) that is itself
  auth-enforcing — least fixpoint over the *resolved* call graph, per
  definition instead of per name.
- Receiver/method resolution handles `self`-receiver calls, UFCS
  (`Type::method`) and trait dispatch where the trait is in the scanned tree;
  anything unresolved (external traits, macros, generics) is **not** granted
  auth — the conservative direction is "keep flagging", never "silently pass"
  (a missed `auth-removed` is a false negative; an extra flag is a labelled
  FP).
- Honest limit: `syn` gives syntax, not control-flow dominance. "Auth
  required on *every path* to the swap call" is approximated by call-graph
  reachability (the current `upgrade-unprotected` reverse-reachability, lines
  951–973, improves resolution but stays a reachability argument, not a
  dataflow proof). Stated as a limitation, not claimed as solved.

### 3.5 Wasm storage-key checks

- Source-level storage rules today key off the literal name `DataKey` (line
  1173) and compare textual shapes (§8.7). The wasm layer complements this
  with real type data: [crates/guard/src/wasm.rs](../../crates/guard/src/wasm.rs)
  already decodes `contractspecv0` — the exported interface plus **public
  UDTs reachable from exported functions** (see
  [docs/research/wasm-storage-layout.md](../research/wasm-storage-layout.md)
  §1: internal storage layout is *not* recoverable; public types are).
- Plan: `guard scan --baseline-wasm <f> --candidate-wasm <f>` (or extend
  `guard wasm diff`) decodes both wasms and diffs the public type specs. A
  public `#[contracttype]` enum whose variant order, discriminants or shapes
  changed — whatever it is named (`VotesStorageKey`, not just `DataKey`) —
  raises a **high** `storage-key-drift` finding from decoded types, and
  `#[contracterror]` enums are excluded from "stored discriminants" wording.
- Limits, stated up front: only publicly reachable types are checkable; the
  internal `DataKey` of a contract that does not export it stays invisible;
  this phase needs built wasms for both refs, which the corpus harness does
  not materialise today — it is staged as an optional phase (section 4,
  Phase F), not part of the G13 subset.

## 4. Phased plan

| Phase | Scope | Owner artifact | Verification | Status |
| --- | --- | --- | --- | --- |
| A | Literal-aware sanitise + per-file parse-error recovery (`parse_warnings`) | `crates/guard/src/scan.rs`, new fixtures (D-Indexer `b'{'`, malformed tree) | `cargo test -p guard`; both corpus parse-failure pairs produce partial reports, not exit 2 | PARTIAL (sanitise SHIPPED in `4903ee7`, D-Indexer now scans; per-file parse recovery NOT DONE — QuickLendX still exit 2) |
| B | `syn` extraction layer behind `FnInfo`/`EnumInfo`; `#[contractimpl]`/`#[contracttrait]` entrypoint recognition | `crates/guard/src/scan.rs` (+ `syn` in workspace `Cargo.toml`) | existing 114 workspace tests stay green; new unit tests per fixture | NOT DONE (`syn` not added; text-level `#[contractimpl]` / trait-impl attribute detection shipped in `55635d6` as part of C/E, not a `syn` layer) |
| C | Impl-block-aware pairing + unchanged-file scoping (G13 items 2–3) | `crates/guard/src/scan.rs` | corpus rerun: 154 same-name + 2 heuristic FPs gone/labelled; controls produce nothing reportable | PARTIAL (unchanged-file scoping SHIPPED in `4903ee7`: controls 156 → 0; impl-block-aware pairing SHIPPED in `55635d6` as a text heuristic: v5 has 0 same-name FPs, 59 → 0; still not `syn`) |
| D | Module-path + `pub use` resolution; move/rename tracking (G13 item 4) | `crates/guard/src/scan.rs` | corpus rerun: 50 moved/renamed FPs paired or labelled `rename-uncertain` | PARTIAL (tree-wide same-signature move suppression SHIPPED in `4903ee7`: 50 moved FPs gone; crate-scoped resolution with whole-tree rename fallback SHIPPED in `55635d6`: 2 Reflector TPs restored, tradehub rename still resolved, v5 0 moved-code FPs; module-path/`pub use` resolution NOT DONE) |
| E | Path-sensitive `require_auth`; helper-vs-entrypoint filtering (G13 item 1 completes the set with A) | `crates/guard/src/scan.rs` | corpus rerun: 15 misattributed FPs resolved; **all baseline TP classes still found**; blend/example-dapp trait-impl changes now caught | PARTIAL (`#[contractimpl]` entrypoint gating SHIPPED in `55635d6`: 15 helper FPs → 0, Blend/dapp/soroswap trait-impl entrypoints now reported, v5 26 TP / 0 FP; path-sensitive `require_auth` and `syn`-resolved call graph NOT DONE) |
| F | Wasm storage-key diff (public UDTs) | `crates/guard/src/wasm.rs`, CLI flag | `guard wasm diff` on two built wasms with a renamed storage enum → high finding | NOT DONE (optional/staged) |
| G | Report/schema/version: `parse_warnings` field in `schemas/report.json` + validator, tool-version bump, CHANGELOG, field-report update, ROADMAP G3/G13 status | `schemas/`, `crates/guard/src/report.rs`, docs | `python scripts/validate-schemas.py`; `python scripts/check-doc-links.py`; corpus evidence committed | PARTIAL (v5 field report + evidence JSON committed, CHANGELOG/ROADMAP/README/submission updated, links and schemas validated; `parse_warnings` schema field + validator and tool-version bump NOT DONE — version stays 3.0.0 by freeze rule) |

The G13 subset = phases A–E. G3 full = A–G. The report digest binds
`tool_version` (a v2 receipt does not verify with v3 —
[docs/submission.md](../submission.md) addendum), so the wave ships as a new
tool version (proposed **4.0.0**: the extraction engine is replaced and
finding locations/IDs may move); version choice is a decision point, the
digest consequence is not optional.

## 5. Decision points

1. Test/fuzz paths: hard-skip vs emit-labelled (`test-context`, excluded from
   verdict). Recommendation: emit-labelled, because a silent skip hides real
   test code that *is* the change.
2. `upgrade-unprotected` on unchanged files: suppress entirely vs label
   `heuristic`. Recommendation: label, keep the rule visible for full-tree
   scans (`--baseline` absent), where whole-tree mode is the point.
3. Rename tracking confidence threshold (exact body-shape match vs
   name+arity+module). Recommendation: name+arity+module for pairing,
   `rename-uncertain` label on ambiguity.
4. Tool version 4.0.0 vs 3.1.0 (see section 4, phase G).

## 6. Production readiness (post-wave)

- `syn` is **syntax, not type checking**: no `cargo check`/rustc inference;
  generics, trait selection and cross-crate types resolve only within the
  scanned tree; `soroban-sdk` itself is not parsed.
- Macros are opaque: attribute *paths* (`#[contractimpl]`, `#[cfg(test)]`,
  `#[only_role(...)]`) are visible; macro *expansion* is not. A helper hidden
  inside a macro stays invisible (conservative direction per §3.4).
- `#[cfg]` is read syntactically, not evaluated; conditionally compiled code
  is handled by the existing attribute-blanking approach, unchanged.
- No dataflow/dominance proof for `require_auth` (§3.4).
- Internal (non-exported) storage layouts remain unrecoverable from wasm
  ([research note](../research/wasm-storage-layout.md)); phase F checks only
  public UDTs.
- Text-level entrypoint gating falls back to the legacy `pub fn` rule when
  neither baseline nor candidate contains a literal `#[contractimpl]` block;
  that keeps synthetic fixtures stable but means a project whose entrypoints are
  entirely macro-generated is still analysed by the old rule.
- Corpus FP reduction is measured only on the 20-pair v5 sample (26 findings,
  26 TP / 0 FP, precision 100%; v4: 95 findings, 21 TP / 74 FP). That is a small
  sample; the 11 zero-finding pairs were audited on 2026-01-01 (9 true negatives, 2 false negatives: `docs/verification/corpus-zero-finding-audit.md`)
  beyond the base-vs-base control scans, so it is not proof of zero FPs on unseen
  repositories. Recall regression (any baseline TP class disappearing) was
  checked manually per finding in [real-scans-v5.md](../field-reports/real-scans-v5.md).
- Partial reports (parse warnings) must never be presented as full-coverage
  verdicts; the verdict line carries the warning count.

## 7. Explicit frozen statement

When this design document was first written (2026-12-29) no scanner code had
changed yet. Since then the G13 subset landed in `4903ee7` and the G13 next wave
in `55635d6`: `crates/guard/src/scan.rs` and
`crates/guard/tests/parser_props.rs` changed, with new evidence in
[real-scans-v4.md](../field-reports/real-scans-v4.md) and
[real-scans-v5.md](../field-reports/real-scans-v5.md). Still frozen and
unchanged: `crates/guard/src/wasm.rs`, `schemas/`,
`scripts/corpus-scan-v3.py`, `contracts/prebuilt/*`, `bin/guard.exe`, the
`v3.0.0` release assets, deployments, and the v1/v2/v3 corpus evidence. Version
remains `3.0.0`; every phase above is marked only from real verification
outputs, and ROADMAP statuses move only from real runs.

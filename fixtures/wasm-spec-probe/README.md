# wasm-spec-probe fixture (E5)

A tiny Soroban contract used to validate `guard wasm inspect` / `guard wasm diff`
against a **real** compiler-emitted `contractspecv0` that contains every spec
entry kind: struct, enum, union, error enum and event.

Source: `src/lib.rs`.

Build (stellar-cli 30.1.0, soroban-sdk 29, wasm32v1-none, from a standalone
crate with this `src/lib.rs` and a `soroban-sdk = "29"` dependency):

```sh
stellar contract build
```

Committed artifact: `probe.wasm` (2763 bytes), SHA-256
`c6555c011324338a3bab44a8cd0cfe68e665683f24cff04af17103b091747bfb`.

The unit test `wasm::tests::inspect_decodes_real_enum_union_error_event_wasm`
asserts the decoded interface. Nothing here is a production contract.

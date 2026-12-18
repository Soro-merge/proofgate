# Contributing to Proofgate

Thanks for helping make Soroban upgrades safer. Small, well-tested changes are welcome:
a new check, a fixture, a documentation correction, or a focused policy improvement.

## Set up

Required for CLI development:
- stable Rust with `rustfmt` and `clippy`
- `wasm32v1-none` for contract development (`rustup target add wasm32v1-none`)
- Stellar CLI 30.1.0 for building or deploying contracts (`stellar --version`)

The scanner and its tests do not need Stellar CLI, network access or testnet keys.

Windows: this repository is developed with the GNU host toolchain and MinGW GCC.
If you do not have MSVC Build Tools, run:

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal
rustup target add wasm32v1-none --toolchain stable-x86_64-pc-windows-gnu
rustup override set stable-x86_64-pc-windows-gnu
```

## Build and verify

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p guard
bash scripts/demo.sh
```

Windows PowerShell:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\demo.ps1
```

Contract wasms must be built with `stellar contract build` in each contract directory,
not with plain `cargo build --target wasm32v1-none`.

## Make one focused change

1. Open an issue describing the behavior and the test that will prove it.
2. Create a branch. Keep unrelated refactors out of the change.
3. Add positive and negative tests. For scanner rules, include a compatible case too:
   appended entry points and enum variants must not become false positives.
4. Keep report digests deterministic: no absolute paths, timestamps or machine-specific data.
5. Run every command above. Do not mark unchecked work as verified in documentation.
6. Update `docs/EXTENDING.md`, the README rule table and `ROADMAP.md` when behavior changes.
7. Open a PR with the change, the test output, and any remaining limitations.

## Rules for on-chain changes

- Never require a mainnet key in tests or in the default demo.
- Do not commit secret keys. Only public addresses and testnet transaction hashes belong in docs.
- A failed assertion must be demonstrated, not described. Add `try_*` or `#[should_panic]` tests
  for blocked upgrade, self-attestation and non-allowlisted attestation paths.
- The guarded contract must remain guarded after an upgrade; keep its storage layout compatible.

## Documentation and evidence

Do not invent scans, field reports, transactions, screenshots, CI results or user adoption.
If something has not been executed yet, mark it **NOT DONE** or **DRAFT** rather than claiming it.
See `docs/EXTENDING.md` for module-level extension instructions and `hackathon/ROADMAP.md`
in the working folder for the completion checklist.

## License

By contributing, you agree that your contributions are licensed under the repository's MIT license.

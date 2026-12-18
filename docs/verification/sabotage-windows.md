# Sabotage and malformed-input checks (Windows)

Executed against the workspace build of `bin/guard.exe` on 2026-12-18.

## Malformed candidate source (controlled error, exit 2)

Command:

```powershell
.\bin\guard.exe scan --baseline fixtures\remediated\baseline --candidate fixtures\malformed
```

Output (stderr):

```text
guard: error: parsing candidate/src/lib.rs: while reading function `upgrade`: unclosed brace
```

Exit code: `2` (usage/IO/parse error, no panic).

## Tampered receipt (exit 1, MISMATCH)

Covered by `scripts/demo.sh` / `scripts/demo.ps1` step 5: modifying `report_digest`
to zeros produces `MISMATCH report_digest` and `MISMATCH: at least one receipt field
does not recompute - do not trust this attestation`, exit code `1`. Real output is in
`git-bash-windows.log` and `clean-clone-windows.log` in this directory.

## Blocked upgrade without quorum (on-chain simulation)

Covered by `scripts/reproduce-blocked-upgrade.sh` / `.ps1`: guarded `upgrade()` fails
simulation with `UnreachableCodeReached` when no passing quorum exists; because the
transaction fails simulation, there is no transaction hash. See
`docs/evidence/testnet.md` for the recorded simulation output and the real allowed
upgrade `cf4de250...` after quorum and delay.

## Forged attestations (on-chain)

The testnet spike recorded in `docs/evidence/testnet.md` verified that self-attestation
by the admin key and attestation from a key outside the immutable allowlist are both
refused on-chain. These paths never produce a successful transaction.

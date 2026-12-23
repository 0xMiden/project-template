# Miden counter

## Structure

- `contracts/counter-account/counter_account.masm` exports two account procedures.
- `contracts/increment-note/increment_note.masm` calls both on the consuming account.
- Each `miden-project.toml` declares a MASM library, namespace and dependencies.
- `integration/src/packages.rs` assembles and loads the format-7 packages.
- `integration/src/bin/increment_count.rs` uses the native client, funding and commitment helpers.
- `integration/tests/counter_test.rs` runs the contracts on MockChain.

Use the [README](README.md) for setup. Rust 1.100.1 is the native host
toolchain. The VM runs the MASM sources. Guest Rust SDK examples in legacy
skills do not apply here. See `rust-sdk-testing-patterns` for MockChain,
`rust-client-patterns` for the client and `local-node-validation` for node checks.

## Verification

Run from the root after editing either contract.

```bash
cargo run --release --locked --bin assemble
cargo test -p integration --release --locked
```

The test rebuilds both packages and checks procedure linkage, an incompatible
wallet and committed counts 0, 1 and 2. Keep the two packages together when
copying them from `contracts/target/` to a frontend. Local-node validation
and any public network submission require separate authorization. The funded
demo takes `--local` or `--testnet`. Follow the README for store isolation.

## Contract invariants

- The slot name in MASM must match `counter_storage_slot()`. The map key is `[0, 0, 0, 1]` and the scalar value occupies element zero.
- Attach the storage schema before registering the component for dynamic linking. Keep the public procedure attributes and the note entry point.
- Account calls replace 16 stack elements. Keep expected results in locals across calls and restore the stack before returning.
- Felt arithmetic wraps in the field. For quantities, check bounds before subtraction and compare canonical integer values in the host.
- Keep the demo public with NoAuth and BasicWallet for P2ID funding. Never use real assets. Confirm publication and consumption independently and read the committed account.

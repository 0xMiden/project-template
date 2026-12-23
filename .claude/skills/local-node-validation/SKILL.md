---
name: local-node-validation
description: Validates Miden contracts against a local node. Covers node setup, Rust binary adaptation, state verification, and troubleshooting. Use after MockChain tests pass to verify contracts work against a real node.
---

# Local Node Validation

Validates that contracts working in MockChain also work against a real Miden node. This catches known MockChain/live-node behavior gaps before they become harder to debug in production or the frontend.

## Why This Matters

MockChain simplifies execution in ways that hide real-world failures:

1. **No automatic block production** -- MockChain requires explicit `prove_next_block()`. A live node produces blocks on its own schedule.
2. **No network transport** -- MockChain does not simulate the network transaction builder (ntx-builder) that handles network notes.
3. **No RPC latency or timeouts** -- MockChain executes locally and instantly. Live nodes have gRPC round-trips with configurable timeouts.
4. **No RPC negotiation** -- The live client sends its version and, once known, the genesis commitment in the `Accept` header. The [node RPC layer](https://github.com/0xMiden/node/blob/v0.18.4/crates/rpc/src/server/accept.rs) checks the media type and requires a matching genesis on selected methods. It ignores the version parameter. The protobuf package defines the API version.
5. **Different scheduling** -- MockChain has no block-production cadence, no RPC round-trip, and no rate limiting, so timing-dependent bugs do not reproduce.

## Prerequisites

- [ ] Run `cargo test -p integration --release --locked` from the project root. Confirm that the v0.19 host assembles both MASM packages and proves two increments.
- [ ] For the standard funded local network, run `cargo run --release --locked --bin increment_count -- --local` from `integration/` and follow the README. Steps 1–4 below describe a separate fee-free test setup.
- [ ] Use a disposable [Rust SDK v0.19.1 checkout](https://github.com/0xMiden/rust-sdk/tree/v0.19.1) for the node. The [startup helper](https://github.com/0xMiden/rust-sdk/blob/v0.19.1/scripts/start-test-node.sh) selects [node v0.18.4](https://github.com/0xMiden/node/releases/tag/v0.18.4) from `miden-node-proto-build` in that checkout's `Cargo.lock`. This release uses protocol 0.19.0 and serves `SyncChainMmrV2`.
- [ ] Check that ports 57291 (RPC), 50101 (validator), 50301 (ntx-builder) and 50051 (prover) are free. Keep existing stores, keys and account exports outside this checkout.

## Step 1: Start a disposable local node

Run the node from the disposable Rust SDK checkout. The helper clears `target/test-node/data` and `data/funders` and overwrites account exports under `data/` on startup.

### Run the counter on loopback

Run `./scripts/start-test-node.sh --install-only` and follow the [startup sequence](https://github.com/0xMiden/rust-sdk/blob/v0.19.1/scripts/start-test-node.sh#L172-L328) manually. Set `MIDEN_VERIFICATION_BASE_FEE=0` for `gen-genesis` and pass `--verification-base-fee 0` to `miden-genesis build`. Skip `miden-remote-prover` and point `--tx-prover.url` at an unused loopback port. The ntx-builder may warn that the prover is unreachable. `ClientBuilder::for_localhost()` proves both counter transactions locally.

### Run the full node stack

For network transactions, include the [transaction prover](https://github.com/0xMiden/node/blob/v0.18.4/bin/remote-prover/src/server/mod.rs#L68). It listens on all IPv4 interfaces (`0.0.0.0:50051`), so run the full helper in a network-isolated environment.

```bash
./scripts/start-test-node.sh --print-rev
MIDEN_VERIFICATION_BASE_FEE=0 make start-node-background
```

The first command prints the node cache key, which starts with `v0.18.4-bins`. The second installs the matching binaries with `cargo install --locked` and returns once the RPC is ready at `http://127.0.0.1:57291`. For foreground logs, use `MIDEN_VERIFICATION_BASE_FEE=0 make start-node` instead.

The helper starts the components in this order.

1. [Build genesis](https://github.com/0xMiden/rust-sdk/blob/v0.19.1/scripts/start-test-node.sh#L202-L218) once with `miden-genesis build`. Bootstrap the validator, node and ntx-builder with `--genesis` pointing to the same `genesis.dat`.
2. [Start the validator](https://github.com/0xMiden/rust-sdk/blob/v0.19.1/scripts/start-test-node.sh#L258-L264) with `--recovery.url` pointing to the sequencer RPC, `--signing-key.hex`, `--encryption-key.hex` and `--storage-key.file`. The bundled `scripts/testdata/insecure-golden-storage-key/storage-key.bundle` is for disposable local tests only.
3. Once the validator is ready, deploy the fee collector even on a fee-free chain. Start the sequencer with its batch-builder wallet ID, then the transaction prover and ntx-builder.

For fee-charging validation, omit `MIDEN_VERIFICATION_BASE_FEE=0` (default base fee 500) and fund the accounts with the local chain's native fee asset. The helper disables the account allowlist by default. `MIDEN_ACCOUNT_ALLOWLIST=1` enables registration and the funding service. It requires a nonzero base fee and ports 50100 and 50401.

### Private notes need a separate service

Skip this step for the public counter note. `ClientBuilder::for_localhost()` configures no note transport. For private notes, run `make start-note-transport-background` from the same Rust SDK checkout after the node is ready. The [transport helper](https://github.com/0xMiden/rust-sdk/blob/v0.19.1/scripts/start-note-transport.sh) uses the matching node 0.18.4 binary, starts with an empty database and listens on port 57292.

In Step 2, add this call after `ClientBuilder::for_localhost()` on both clients.

```rust
.note_transport(Arc::new(
    miden_client::note_transport::grpc::GrpcNoteTransportClient::new(
        "http://127.0.0.1:57292".to_string(),
        10_000,
    ),
))
```

After the creating transaction commits and the sender syncs, call `send_private_note_with_proof(note, &address, inclusion_proof)`. Check receipt separately. `sync_state()` logs transport failures and continues chain sync.

## Step 2: Add a localhost client helper

Add `setup_local_client()` alongside `setup_client(network)` in `integration/src/helpers.rs`. Reuse its imports, including `miden_client_sqlite_store::ClientBuilderSqliteExt` for `.sqlite_store(..)`. The template enables the `tonic` feature of `miden-client`.

```rust
pub async fn setup_local_client() -> Result<ClientSetup> {
    let data = std::path::PathBuf::from(std::env::var("TEST_DATA")?);
    let keystore = Arc::new(
        FilesystemKeyStore::new(data.join("local-keystore"))
            .context("Failed to initialize local keystore")?,
    );

    let client = ClientBuilder::for_localhost()
        .sqlite_store(data.join("local-store.sqlite3"))
        .authenticator(keystore.clone())
        .build()
        .await
        .context("Failed to build local Miden client")?;

    Ok(ClientSetup { client, keystore })
}
```

`for_localhost()` wraps the default gRPC transport in `VerifyingRpcClient`. For a custom endpoint, `.grpc_client(..)` also verifies responses. `.rpc(..)` uses the client as supplied.

**There is no debug-mode switch.** `ClientBuilder::in_debug_mode`, `Client::in_debug_mode`, the `DebugMode` type, the CLI `--debug` flag and the `MIDEN_DEBUG` environment variable do not exist — a `.in_debug_mode(..)` line will not compile. What replaced them is a debug adapter, and it is narrower than it sounds: the CLI has its own `dap` feature that is **not** enabled by default, so a stock `miden-client` binary exposes nothing. Built with it, `--start-debug-adapter <ADDR>` (optionally `--record <FILE>`) is accepted by exactly two commands — `exec` and `consume-notes`. Passing it to `mint`, `transfer`, `swap` or a PSWAP command is an unknown-argument error. MASM print-style debugging goes through the `miden::core::debug` procedures, which print unconditionally, so there is nothing to gate.

`build()` fails with `ClientInitializationError` if **either** the RPC client or the store is missing — they are two independent checks, so supplying only one is not enough.

## Step 3: Create a local validation binary

Use `integration/src/bin/increment_count.rs` as the starting point for `integration/src/bin/validate_local.rs`. Replace network selection and client setup with `setup_local_client().await?`. For the fee-free chain in Step 1, omit the faucet prompt and the `ensure_accounts_funded` import and call in the local copy. That helper waits for public funding notes. Keep the funded example unchanged.

Keep the following steps in the local binary.
1. Call `setup_local_client()` with `TEST_DATA` set as in Step 4
2. Call `client.sync_state().await?` before the first submission to obtain genesis, the chain tip and `ProtocolConfig`. The native fee asset comes from this configuration.
3. Build contracts (same as the existing binary)
4. Create accounts, create notes, submit transactions
5. Sync again after each transaction submission
6. Use `wait_for_commit` for each submitted transaction ID. It polls `sync_state` and reports discarded transactions and timeouts. A pending local account update does not establish commitment.
7. Verify final state matches MockChain test expectations
8. Print clear pass/fail for each verification step

## Step 4: Run and Verify

From the template root, use fresh local paths for this genesis. Run the binary from `integration/`.

```bash
TEST_DATA="$(mktemp -d)" || exit 1
export TEST_DATA
cd integration
cargo run --bin validate_local --release --locked
```

The sender publishes the increment note. The counter consumes it in a separate transaction. After both commit, the counter must read `1`.

### Verification Checklist

- [ ] `sync_state()` succeeds against the expected genesis
- [ ] Account creation succeeds (account appears after sync)
- [ ] Note publication succeeds (transaction accepted by node)
- [ ] Note consumption succeeds (state transitions as expected)
- [ ] Final state matches MockChain test expectations
- [ ] No RPC timeout errors
- [ ] Node logs show no errors

## Step 5: Inspect Node Logs

In the Rust SDK checkout, inspect `target/test-node/data/logs/`. The helper writes separate files such as `bootstrap.log`, `validator.log`, `sequencer.log` and `ntx-builder.log`. Set `RUST_LOG` before starting the helper to change verbosity.

Look for:
- Transaction acceptance/rejection messages
- Block production confirmations
- Error or warning lines

For a manual run, stop only the processes you started. For the SDK helper, use `make stop-note-transport` if you started the transport, then `make stop-node` in the same disposable checkout. The stop scripts use PID files and fall back to matching the checkout's installed binary paths.

## Troubleshooting

| Symptom | Cause | Fix |
|---------|-------|-----|
| `Unavailable` RPC error | Node not running or wrong port | Start node, verify the sequencer's RPC is listening on 57291 |
| `RpcError::AcceptHeaderError` | Unsupported media type or missing or mismatched genesis | Check the endpoint, genesis and client store. A fresh node needs a matching client store. |
| Sync stops at a validator configuration change | Client or node cannot follow the quorum change | Use client 0.19.1 with node 0.18.4 and verify that sync advances across the change via `SyncChainMmrV2` |
| `miden-validator start` exits immediately | Missing recovery URL or validator key material | Check the helper's `--recovery.url` and `--storage-key.file` arguments and the validator log |
| Bootstrap rejects a flag | Mixed node binaries or genesis commands | Check `--print-rev` and use the helper's `miden-genesis build` and `bootstrap --genesis` sequence |
| Sequencer fails to start | Missing fee collector or batch-builder wallet ID | Create and deploy the fee collector, then pass `--batch.builder.wallet-account-id` |
| Account creation rejected by allowlist | Registration required | Use `MIDEN_ACCOUNT_ALLOWLIST=1` to test registration, or disable the allowlist for ordinary local validation |
| Private notes never arrive | No note transport configured | `ClientBuilder::for_localhost()` sets none — run `make start-note-transport-background` and pass `.note_transport(..)` |
| Transaction rejected | Invalid proof or state | Check the transaction inputs, contract code and sequencer log before retrying |
| Account not found after creation | Haven't synced | Call `sync_state()` after account creation |
| Store errors or deserialization failures | Stale state from previous session (or artifacts from an earlier protocol version, which do not round-trip) | Preserve the existing data and use fresh disposable paths for a matching genesis |
| `.sqlite_store(..)` does not compile | Extension trait not in scope | `use miden_client_sqlite_store::ClientBuilderSqliteExt;` |
| Block not produced | Node produces blocks on the sequencer's configured cadence | Submit a transaction; check the sequencer's `--block.interval` (and `--batch.interval`) settings, or consult `miden-node sequencer --help` |

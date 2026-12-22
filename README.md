# Miden counter

Publish a note from a wallet and consume it on a public counter. The component and
note run in Miden Assembly (MASM). The native Rust host assembles both packages,
creates the accounts, submits transactions and reads the committed count.

## Installation

Install [Rust with rustup](https://rustup.rs/). Run these commands from the
workspace root. The first build needs access to the crates in `Cargo.lock`.

```bash
rustup toolchain install 1.100.1 --profile minimal --component rustfmt,clippy
cargo run --release --locked --bin assemble
cargo test -p integration --release --locked -- --nocapture
```

The workspace uses Rust 1.100.1, client and SQLite store 0.19.1, protocol,
standards and testing 0.19.0, and VM packages 0.36.7. Cargo builds the host.
The host reads the MASM sources directly. Assembly and MockChain need no node,
wallet, contract compiler installation or network funding.

## What runs where

| Source | Role |
| --- | --- |
| [counter_account.masm](contracts/counter-account/counter_account.masm) | Exports `get_count` and `increment_count` as account procedures |
| [increment_note.masm](contracts/increment-note/increment_note.masm) | Calls those procedures on the consuming account and checks both the returned and stored count |
| [packages.rs](integration/src/packages.rs) | Resolves MASM dependencies, adds the component schema and links the note |
| [counter_test.rs](integration/tests/counter_test.rs) | Executes the note on MockChain and checks committed storage |
| [increment_count.rs](integration/src/bin/increment_count.rs) | Runs the funded demo on the selected network |
| [helpers.rs](integration/src/helpers.rs) and [funding.rs](integration/src/funding.rs) | Build accounts, consume public fee notes and wait for commitments |

### Build and load packages

Each contract directory contains a `miden-project.toml` manifest and a MASM
library. The assembler loads core, protocol and the transaction kernel from
the locked crates into an in-memory registry. The versions in the MASM
manifests identify the libraries inside those crates. For example, protocol
crate 0.19.0 supplies the MASM library version 0.17.2.

`CounterPackages::build()` assembles the component, adds the map schema required
by `AccountComponent::from_package` and registers that complete package.
The schema contributes to its dependency commitment. The note resolves
`counter-account` from this registry and calls the exported procedure roots
dynamically. The command writes both format-7 packages, reads them back
and checks that the note depends on this component.

```text
contracts/target/counter-account.masp
contracts/target/increment-note.masp
```

The assembler prints the account package's dependency commitment and the
note script root. The root identifies the script. Each note also has a
fresh serial number and its own ID. To load an existing pair, pass the
directory to `CounterPackages::load`. Rebuild both after changing either
project. To add another component, give it a manifest, MASM exports and
storage schema, register it before its dependents, and exercise each
procedure from a transaction in `integration/tests/`.

### Check the state transition

The map slot is `counter_account::counter_contract::count_map`. Rust and
Web clients pass the raw word `[0, 0, 0, 1]` and read element zero of
`[count, 0, 0, 0]`. The initial zero is the empty map value.
`add.1` uses field arithmetic.

The test builds both packages from source, checks the note's calls and
tries the first note on a plain wallet. The attempt must fail and leave
the note unspent. It then consumes two distinct notes on the counter,
proves a block after each transaction and checks the committed counts
0 → 1 → 2, the nullifiers and the untouched reverse key.

## Run the funded demo

The example uses a public counter with `NoAuth` and `BasicWallet`. Anyone can
act on it, including spending its assets. Use only disposable test assets.
The sender has a separate signing key. Keep each chain's store and keys
together. Use a fresh demo directory for a new genesis or an incompatible
older client. Preserve any previous database, private state and keys.

### Local network

Start a [local v0.18.4 node with funding](https://docs.miden.xyz/builder/tools/clients/local-node-testing/).
From the project root run the following command. It rebuilds the packages,
connects to localhost on port 57291 and uses `integration/.miden-local-v0.19/`.

```bash
(cd integration && cargo run --release --locked --bin increment_count -- --local)
```

Leave it running. In another terminal, request one public funding note
for each printed hex ID. Run this command twice, setting `ID` first to
the counter ID and then to the sender ID.

```bash
curl -fsS http://localhost:50401/request-funds \
  -H 'Content-Type: application/json' \
  -d "{\"account_id\":\"$ID\",\"amount\":1000000}"
```

### Optional Testnet

Only run this command if you intend to create accounts and submit Testnet
transactions. It uses `integration/.miden-demo-v0.19/` and the Testnet prover.
Request public funding notes for both IDs at the [Testnet faucet](https://faucet.testnet.miden.io/).

```bash
(cd integration && cargo run --release --locked --bin increment_count -- --testnet)
```

### Verify the result

On either network, the demo checks admission and looks for standard P2ID
notes containing the chain's native fee asset. It waits up to ten minutes
per account for funding. A faucet receipt only confirms the request.
The counter needs BasicWallet to consume its payment even with NoAuth.

The first committed state change publishes the new account. After funding,
the sender publishes the increment note. The client waits for commitment,
then submits that same note for consumption on the counter. After the second
commitment the client reads the account and checks for
`Verified committed counter value: 1`. A timeout does not cancel a submission.
Check transaction IDs and sync before retrying. Each run creates new accounts.

### Verify the Testnet deployment

[Miden Verify 0.9.0](https://github.com/walnuthq/miden-verify/releases/tag/v0.9.0)
uploads the MASM sources and manifests under `contracts/`. The note's
`../counter-account` dependency lets the verifier rebuild it without the
Rust host. From the project root, set `COUNTER_ID` and `NOTE_ID` to the hex
values printed as `Counter account ID` and `Counter note hash`, respectively.

```bash
miden-verify "$COUNTER_ID" --network-id mtst --project-path contracts --entrypoint counter-account
miden-verify "$NOTE_ID" --network-id mtst --project-path contracts --entrypoint increment-note
```

### Use the counter in the frontend

For a matching frontend checkout beside this project, copy both files together.

```bash
cp contracts/target/counter-account.masp contracts/target/increment-note.masp ../frontend-template/public/packages/
```

Set `VITE_MIDEN_COUNTER_ADDRESS` to the public counter ID on the frontend's
network and restart Vite. Its default network is Testnet. The browser builds
the note from the second package. An older deployment can have different
procedure roots even when its slot name and key match. Use a fresh deployment
of this component when its roots change.

## Development

See [CLAUDE.md](CLAUDE.md) and `.cursorrules` for the verification steps.
The contract edit hook reassembles both packages. Run the tests separately.

The design draws on the [Walnut Miden Playground counter](https://github.com/walnuthq/miden-playground/tree/bcd9ac066f2c2757ecd8c1cb73d3dc17ff461c0a/apps/api/examples/counter-contract)
and its [MASM migration notes](https://github.com/walnuthq/miden-playground/blob/bcd9ac066f2c2757ecd8c1cb73d3dc17ff461c0a/spec/remove-rust.md).
This implementation keeps the Miden template's storage interface and
packages the schema with the account.

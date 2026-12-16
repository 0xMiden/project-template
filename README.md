# Miden Project

A workspace structure for building Miden smart contract applications.

## **Installation**

Before getting started, ensure you have the following prerequisites:

1. **Install Rust** - Make sure you have Rust installed on your system. If not, install it from [rustup.rs](https://rustup.rs/)

2. **Install midenup toolchain** - Follow the installation instructions at: <https://github.com/0xMiden/midenup>

The integration crate targets Miden v0.19 on Rust 1.100.1. Contracts use the
0.17.0 toolchain selected by `miden-toolchain.toml` and the Rust nightly pinned
in `contracts/rust-toolchain.toml`. Check for stale `MIDENUP_TOOLCHAIN` or
`CARGO_MIDEN` overrides before relying on the project pin. From the project
root, install the contract tools with `midenup install`.

In each new shell, enable managed builds for the integration crate. The helper
runs `miden build` from the contract directory so midenup selects this project's
toolchain even after you work on another project.

```bash
export MIDENUP_HOME="$(midenup show home)"
miden midenc --version  # midenc 0.11.0
```

For a direct plugin or plain `cargo check`, use the versioned executable.
The shared `opt` link can change when another project selects its toolchain.

```bash
export CARGO_MIDEN="$(midenup show home)/toolchains/0.17.0/opt/cargo-miden"
"$CARGO_MIDEN" miden --version  # cargo-miden 0.11.0
```

`CARGO_MIDEN` takes precedence. With neither variable set, the integration
helper runs `cargo miden` for standalone plugin installations.

For existing projects, see the [migration guide](https://docs.miden.xyz/builder/migration).

## **Structure**

```text
miden-project/
├── contracts/                   # Each contract as individual crate
│   ├── rust-toolchain.toml      # Rust nightly for contracts
│   ├── counter-account/         # Example: Counter account contract
│   └── increment-note/          # Example: Increment note contract
├── integration/                 # Integration crate (scripts + tests)
│   ├── src/
│   │   ├── bin/                 # Rust binaries for on-chain interactions
│   │   ├── config.rs            # Temporary config file (do not modify!)
│   │   ├── helpers.rs           # Temporary helper file (do not modify!)
│   │   └── lib.rs
│   └── tests/                   # Test files
├── Cargo.toml                   # Workspace root
└── rust-toolchain.toml          # Rust toolchain for the integration crate
```

## **Design Philosophy**

This workspace follows a clean separation of concerns:

### **Contracts Folder - Miden Development**

The `contracts/` folder is your primary working directory when writing Miden smart contract code. Each contract is organized as its own individual crate, allowing for:

- Independent versioning and dependencies
- Clear isolation between different contracts
- Easy contract management and modularization

When you're working on Miden Rust code (writing smart contracts), you'll be working in the `contracts/` directory.

### **Integration Crate - Scripts and Testing**

The `integration/` crate is your working directory for interacting with compiled contracts. All on-chain interactions, scripts, and tests are housed within this single crate. This includes:

- **Binaries** (`src/bin/`): Rust executables for deploying and interacting with your contracts on-chain
- **Tests** (`tests/`): Integration tests for validating your contract behavior

This structure provides flexibility as your application grows, allowing you to add custom dependencies, sophisticated tooling, and independent configuration specific to your deployment and testing needs.

> **Important Note**: The `helpers.rs` file inside the `integration/` crate is temporary and exists only to facilitate current development workflows. **Do not modify this file unless you know what you are doing!** It will be removed in future versions.

## **Adding New Contracts**

To create a new contract crate, run the following command from the workspace root:

```bash
miden new --account contracts/my-account
```

Keep the contract separate from the integration workspace. If `miden new` adds
`contracts/my-account` to `[workspace].members` in the root `Cargo.toml`, remove that entry.
In `contracts/my-account/Cargo.toml`, add the following line under `[build-dependencies]`
so the SDK macros can use `syn::visit_mut`.

```toml
syn = { version = "2", features = ["visit-mut"] }
```

## **Adding Binaries for On-Chain Interactions**

Binaries are used for deploying contracts and performing on-chain interactions. To add a new binary:

1. Create a new `.rs` file in `integration/src/bin/` (e.g., `deploy_contract.rs`)
2. Write your binary code as a standard Rust executable with a `main()` function
3. Run the binary using the commands shown below

## **Testing Your Contracts**

Tests are located in `integration/tests/`. To add a new test:

1. Create a new test file in `integration/tests/` (e.g., `my_contract_test.rs`)
2. Write your test functions using the standard Rust testing framework
3. Run tests using the commands shown below

## **Commands**

### Compile a Contract

```bash
# Run the build from the contract directory so rustup selects the pinned nightly
cd contracts/counter-account
miden build --release
```

Each contract also has a thin `build.rs` that delegates to
`miden-sdk-build-script-support`, keeping plain `cargo check` and IDE analysis working. The
helper populates the Miden package cache with the contract's compiled dependencies, so the SDK
macros resolve them without a manual build. For plain Cargo or IDE builds,
set `CARGO_MIDEN` as shown above or put `cargo-miden` on `PATH`.

### Run a Binary

The testnet demo creates `integration/.miden-demo-v0.19/` on first use and
reuses its `store.sqlite3` and `keystore/` on subsequent runs.

**Upgrading from v0.17?** The v0.19 client cannot decode the RPC limits cached
by a synced v0.17 client. Start with a fresh demo directory. Keep your old
store, keys, exports and private note data separate. Never delete or overwrite
them to resolve a decoding error. The demo does not migrate existing accounts.

The example prints two account IDs and waits for funding. While it runs, request
public funding notes for both IDs at the [testnet faucet](https://faucet.testnet.miden.io/).
The `funding.rs` helper consumes those notes to pay transaction fees. The example
then publishes and consumes the increment note, waits for confirmation, and
checks that the counter is `1`. The MockChain test below needs no network funding.

```bash
# Navigate to integration crate and run a binary
cd integration
cargo run --release --bin increment_count
```

### Run Tests

```bash
# Navigate to integration crate and run tests
cd integration
cargo test                      # Run all tests
cargo test counter_test         # Run specific test file
```

## **Extending the Workspace**

If you need to extend the workspace with new crates (for example, to add libraries or additional tools), it is recommended to add these new crates in the root of the project directory. This helps keep the project structure clean and makes it easier to manage dependencies and workspace configuration.

To add a new crate to the workspace:

1. From the project root, run:
   ```bash
   cargo new my-new-crate
   ```
2. Then add the crate path (e.g., `my-new-crate`) to the `[workspace].members` section of your `Cargo.toml`.

**Note:** Avoid adding new crates as subdirectories under `contracts/` or `integration/`, unless they are intended to be contract crates or part of integration specifically. Keeping new crates at the root makes the project easier to understand and maintain.

## AI Developer Experience

This template includes resources for AI-assisted development:
- `CLAUDE.md` — Project context loaded automatically by Claude Code
- `.cursorrules` — Project-level guidance for Cursor
- `.claude/skills/` — On-demand skill files for Miden SDK patterns, pitfalls, testing, and source exploration
- `.claude/hooks/build-contracts.sh` — Automatic build verification after contract edits

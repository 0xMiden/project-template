use integration::funding::ensure_accounts_funded;
use integration::helpers::{
    counter_storage_slot, create_account_from_package, create_basic_wallet_account, setup_client,
    wait_for_commit, AccountCreationConfig, ClientSetup, DemoNetwork, COUNTER_STORAGE_KEY,
};

use anyhow::{bail, ensure, Context, Result};
use integration::packages::CounterPackages;
use miden_client::{
    account::{component::InitStorageData, StorageMapKey},
    transaction::TransactionRequestBuilder,
};
use miden_standards::testing::note::NoteBuilder;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let network = match args.as_slice() {
        [arg] if arg == "--local" => DemoNetwork::Local,
        [arg] if arg == "--testnet" => DemoNetwork::Testnet,
        _ => bail!("Usage: increment_count --local | --testnet"),
    };
    let packages = CounterPackages::build()?;

    // instantiate client
    let ClientSetup {
        mut client,
        keystore,
    } = setup_client(network).await?;

    let sync_summary = client.sync_state().await?;
    println!("Latest block: {}", sync_summary.block_num);

    // Create the counter account with initial component storage.
    let counter_storage_slot = counter_storage_slot()?;
    let mut init_storage_data = InitStorageData::default();
    init_storage_data
        .insert_map_entry(counter_storage_slot.clone(), COUNTER_STORAGE_KEY, 0_u64)
        .context("Failed to seed counter storage")?;
    let counter_cfg = AccountCreationConfig {
        init_storage_data,
        ..Default::default()
    };

    // create counter account
    let counter_account =
        create_account_from_package(&mut client, Arc::new(packages.account), counter_cfg)
            .await
            .context("Failed to create counter account")?;

    // Create a separate sender account using only the BasicWallet component
    let sender_cfg = AccountCreationConfig::default();
    let sender_account = create_basic_wallet_account(&mut client, keystore, sender_cfg)
        .await
        .context("Failed to create sender wallet account")?;
    println!("Counter account ID: {}", counter_account.id().to_hex());
    println!("Sender account ID: {}", sender_account.id().to_hex());
    let faucet = match network {
        DemoNetwork::Local => "http://localhost:50401/request-funds",
        DemoNetwork::Testnet => "https://faucet.testnet.miden.io/",
    };
    println!("Request public funding notes for both accounts at {faucet}");
    ensure_accounts_funded(&mut client, &[counter_account.id(), sender_account.id()]).await?;

    // Build the increment note directly from the compiled package.
    let counter_note = NoteBuilder::new(sender_account.id(), client.rng())
        .package(packages.note)
        .tag(0)
        .build()
        .context("Failed to create counter note from package")?;
    println!("Counter note hash: {:?}", counter_note.id().to_hex());

    // build and submit transaction to publish note
    let note_publish_request = TransactionRequestBuilder::new()
        .own_output_notes(vec![counter_note.clone()])
        .build()
        .context("Failed to build note publish transaction request")?;

    let note_publish_tx_id = client
        .submit_new_transaction(sender_account.id(), note_publish_request)
        .await
        .context("Failed to create note publish transaction")?;

    println!(
        "Note publish transaction ID: {:?}",
        note_publish_tx_id.to_hex()
    );
    wait_for_commit(&mut client, note_publish_tx_id).await?;

    let consume_note_request = TransactionRequestBuilder::new()
        .input_notes([(counter_note, None)])
        .build()
        .context("Failed to build consume note transaction request")?;

    let consume_tx_id = client
        .submit_new_transaction(counter_account.id(), consume_note_request)
        .await
        .context("Failed to create consume note transaction")?;

    println!("Consume transaction ID: {:?}", consume_tx_id.to_hex());
    wait_for_commit(&mut client, consume_tx_id).await?;

    let counter_account = client
        .get_account(counter_account.id())
        .await?
        .context("Missing counter account")?;
    let count = counter_account.storage().get_map_item(
        &counter_storage_slot,
        StorageMapKey::new(COUNTER_STORAGE_KEY),
    )?[0]
        .as_canonical_u64();
    ensure!(count == 1, "Expected counter value 1, got {count}");
    println!("Verified committed counter value: {count}");

    Ok(())
}

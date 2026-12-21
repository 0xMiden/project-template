use anyhow::{Context, Result};
use integration::{
    helpers::{counter_storage_slot, COUNTER_STORAGE_KEY},
    packages::CounterPackages,
};
use miden_client::{
    account::{
        component::{BasicWallet, InitStorageData, NoAuth},
        Account, AccountBuilder, AccountComponent, AccountType, StorageMapKey,
    },
    assembly::MastNodeExt,
    errors::TransactionExecutorError,
    transaction::RawOutputNote,
    vm::ExecutionError,
    Word,
};
use miden_standards::testing::note::NoteBuilder;
use miden_testing::{Auth, MockChain};
use rand::{rngs::StdRng, SeedableRng};

fn assert_count(account: &Account, expected: u32) -> Result<()> {
    let slot = counter_storage_slot()?;
    assert_eq!(
        slot.as_str(),
        "counter_account::counter_contract::count_map"
    );
    assert_eq!(COUNTER_STORAGE_KEY, Word::from([0, 0, 0, 1_u32]));
    let read = |key| {
        account
            .storage()
            .get_map_item(&slot, StorageMapKey::new(key))
    };
    assert_eq!(read(COUNTER_STORAGE_KEY)?, Word::from([expected, 0, 0, 0]));
    assert_eq!(read(Word::from([1_u32, 0, 0, 0]))?, Word::empty());
    Ok(())
}

#[tokio::test]
async fn counter_test() -> Result<()> {
    let packages = CounterPackages::build()?;
    let mut storage = InitStorageData::default();
    storage.insert_map_entry(counter_storage_slot()?, COUNTER_STORAGE_KEY, 0_u64)?;
    let component = AccountComponent::from_package(packages.account, &storage)?;

    // Both calls must target procedures of the component used to build this account.
    assert_eq!(component.procedures().count(), 2);
    let linked_root = |name: &str| -> Result<Word> {
        let path = format!("counter_account::counter_contract::{name}");
        let root = component
            .get_procedure_root_by_path(path.as_str())
            .context(path)?;
        assert!(packages
            .note
            .mast_forest()
            .nodes()
            .iter()
            .any(|node| node.is_external() && node.digest() == Word::from(root)));
        Ok(Word::from(root))
    };
    let get_count_root = linked_root("get_count")?;
    linked_root("increment_count")?;
    let entry = packages
        .note
        .manifest
        .exports()
        .find_map(|export| export.as_procedure())
        .context("missing increment note entry point")?;
    assert!(entry.attributes.has("note_script"));
    let note_root = entry.digest;

    let mut builder = MockChain::builder();
    let sender = builder.add_existing_wallet(Auth::basic_falcon())?;
    let counter = AccountBuilder::new([3; 32])
        .account_type(AccountType::Public)
        .with_component(component)
        .with_component(BasicWallet)
        .with_component(NoAuth)
        .build_existing()?;
    let id = counter.id();
    builder.add_account(counter)?;

    let mut rng = StdRng::seed_from_u64(0);
    let mut notes = Vec::new();
    for _ in 0..2 {
        let note = NoteBuilder::new(sender.id(), &mut rng)
            .package(packages.note.clone())
            .tag(0)
            .build()?;
        assert_eq!(Word::from(note.script().root()), note_root);
        builder.add_output_note(RawOutputNote::Full(note.clone()));
        notes.push(note);
    }
    assert_ne!(notes[0].id(), notes[1].id());
    let mut chain = builder.build()?;
    assert_count(chain.committed_account(id)?, 0)?;

    // A wallet without the counter component cannot resolve the note's calls.
    let wrong_account = chain
        .build_transaction(sender)
        .authenticated_input_note(notes[0].id())
        .build()?;
    let error = wrong_account
        .execute()
        .await
        .expect_err("ordinary wallet consumed a counter note");
    assert!(
        matches!(
            error,
            TransactionExecutorError::TransactionProgramExecutionFailed(
                ExecutionError::ProcedureNotFound { root_digest, .. }
            ) if root_digest == get_count_root
        ),
        "unexpected wallet failure: {error:?}"
    );
    assert!(chain.is_note_unspent(&notes[0].nullifier()));

    for (expected, note) in [1, 2].into_iter().zip(notes) {
        assert!(chain.is_note_committed(&note.id()));
        let tx = chain
            .build_transaction(id)
            .authenticated_input_note(note.id())
            .build()?;
        let executed = tx.execute().await?;
        chain.add_pending_executed_transaction(&executed)?;
        chain.prove_next_block()?;
        assert!(chain.is_note_consumed(&note.nullifier()));
        assert_count(chain.committed_account(id)?, expected)?;
        println!("Verified committed counter value: {expected}");
    }
    Ok(())
}

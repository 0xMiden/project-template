//! Assemble the counter and link its note against the exact component we deploy.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{anyhow, ensure, Context, Result};
use miden_assembly::{Assembler, ProjectTargetSelector};
use miden_core_lib::CoreLibrary;
use miden_mast_package::{Package, Section, SectionId, TargetType};
use miden_package_registry::{InMemoryPackageRegistry, PackageCache};
use miden_protocol::{
    account::component::{AccountComponentMetadata, SchemaType, StorageSchema, StorageSlotSchema},
    transaction::TransactionKernel,
    utils::serde::Serializable,
    ProtocolLib,
};

use crate::helpers::counter_storage_slot;

pub struct CounterPackages {
    pub account: Package,
    pub note: Package,
}

fn assembly_inputs() -> Result<(PathBuf, InMemoryPackageRegistry)> {
    // A shared Cargo target directory can reuse a binary across worktrees.
    let manifest =
        std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_else(|| env!("CARGO_MANIFEST_DIR").into());
    let contracts = Path::new(&manifest).join("../contracts");
    let mut registry = InMemoryPackageRegistry::default();
    for package in [
        CoreLibrary::default().package(),
        ProtocolLib::default().package(),
        TransactionKernel::package(),
    ] {
        registry.cache_package(package)?;
    }
    Ok((contracts, registry))
}

impl CounterPackages {
    /// Build from source, write the two portable packages and read back the bytes consumers use.
    pub fn build() -> Result<Self> {
        let (contracts, mut registry) = assembly_inputs()?;
        // MASM describes the code. AccountComponent::from_package also needs a storage schema.
        let mut account = assemble(&contracts, "counter-account", &mut registry)?;
        let map = StorageSlotSchema::map(
            "Counter by key",
            SchemaType::native_word(),
            SchemaType::native_felt(),
        );
        let metadata = AccountComponentMetadata::new("counter_account::counter_contract")
            .with_version(account.version.clone())
            .with_storage_schema(StorageSchema::new([(counter_storage_slot()?, map)])?);
        account.sections.push(Section::new(
            SectionId::ACCOUNT_COMPONENT_METADATA,
            metadata.to_bytes(),
        ));

        // The metadata participates in the dependency commitment. Link only after adding it.
        let account = Arc::new(account);
        registry.cache_package(account.clone())?;
        let note = assemble(&contracts, "increment-note", &mut registry)?;

        let output = contracts.join("target");
        std::fs::create_dir_all(&output)?;
        account.write_masp_file(&output)?;
        note.write_masp_file(&output)?;
        Self::load(&output)
    }

    /// Reject a stale or mixed pair before constructing a transaction.
    pub fn load(directory: &Path) -> Result<Self> {
        let read = |file: &str| {
            let path = directory.join(file);
            Package::deserialize_from_file(&path)
                .with_context(|| format!("Failed to load {}", path.display()))
        };
        let account = read("counter-account.masp")?;
        let note = read("increment-note.masp")?;
        let dependency = account.to_dependency();
        ensure!(
            account.kind == TargetType::AccountComponent
                && note.kind == TargetType::Note
                && note.manifest.dependencies().any(|d| d == &dependency),
            "Rebuild both packages together: increment-note does not link to this counter-account"
        );
        Ok(Self { account, note })
    }
}

fn assemble(
    contracts: &Path,
    name: &str,
    registry: &mut InMemoryPackageRegistry,
) -> Result<Package> {
    let path = contracts.join(name).join("miden-project.toml");
    let package = Assembler::default()
        .with_warnings_as_errors(true)
        .for_project_at_path(&path, registry)
        .and_then(|mut project| project.assemble(ProjectTargetSelector::Library, "release"))
        .map_err(|err| anyhow!("Failed to assemble {}: {err:?}", path.display()))?;
    Ok(Arc::unwrap_or_clone(package))
}

#[test]
fn verify_note_from_source() -> Result<()> {
    use miden_protocol::note::NoteScript;

    // Miden Verify starts with the built-ins and no host-registered counter.
    let (contracts, mut registry) = assembly_inputs()?;
    let source = assemble(&contracts, "increment-note", &mut registry)?;
    let deployed = CounterPackages::build()?;
    assert_eq!(
        NoteScript::from_package(&source)?.root(),
        NoteScript::from_package(&deployed.note)?.root()
    );
    Ok(())
}

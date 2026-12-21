use integration::packages::CounterPackages;
use miden_protocol::note::NoteScript;

fn main() -> anyhow::Result<()> {
    let packages = CounterPackages::build()?;
    println!(
        "contracts/target/counter-account.masp: {}",
        packages.account.dependency_commitment()
    );
    println!(
        "contracts/target/increment-note.masp: {}",
        NoteScript::from_package(&packages.note)?.root()
    );
    Ok(())
}

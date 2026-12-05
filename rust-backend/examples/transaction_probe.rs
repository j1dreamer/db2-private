//! Isolated compatibility probe; operates only on a disposable test database.
use db2_protocol::{
    inventory,
    storage::{ProfileStore, WriteError},
};
use std::path::Path;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert_eq!(
        args.len(),
        2,
        "usage: transaction_probe <disposable database>"
    );
    let mut store = ProfileStore::open(Path::new(&args[1])).expect("open");
    store
        .mutate(1, 12345, |_, profile| {
            inventory::consume(profile, 102, 3, 0).map_err(|_| WriteError::Rejected)
        })
        .expect("deduct");
}

//! Offline compatibility probe. Never writes to the source SQLite database.
use db2_protocol::storage::ProfileReader;
use std::path::Path;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("Usage: read_profile <database> <account-id>");
        std::process::exit(2);
    }
    let account: i64 = args[2].parse().expect("account-id must be an integer");
    let reader = ProfileReader::open(Path::new(&args[1])).expect("open read-only database");
    let player = reader.player(account).expect("read player");
    println!(
        "{}",
        serde_json::to_string(&player).expect("serialize player")
    );
}

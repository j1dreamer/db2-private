use db2_protocol::catalog;
use std::path::Path;
fn main() {
    let p = std::env::args().nth(1).unwrap();
    println!(
        "{}",
        serde_json::to_string(&catalog::table(Path::new(&p), "smap").unwrap()).unwrap()
    );
}

// Test fixture for the Windows loopback smoke test only.
use std::sync::{atomic::AtomicBool, Arc};
fn main() {
    let dir = std::env::args_os()
        .nth(1)
        .expect("supply an isolated test folder");
    let root = std::path::Path::new(&dir);
    assert!(root.ends_with("tv-fixture") && !root.join("TVBrowser").exists());
    harbor_cast::serve(root, Arc::new(AtomicBool::new(false)), true, || false, |s| {
        println!("{s}")
    })
    .unwrap();
}

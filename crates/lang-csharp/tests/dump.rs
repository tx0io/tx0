//! Prints the errors and, with `TX0_TREE`, the tree of the file in `TX0_FILE`, to look into
//! a parse by hand.
//!
//! ```text
//! TX0_FILE=Program.cs cargo test --test dump -- --ignored --nocapture
//! ```

mod support;

#[test]
#[ignore = "needs TX0_FILE"]
fn dump() {
    let path = std::env::var("TX0_FILE").expect("TX0_FILE names a file");
    let text = std::fs::read(&path).expect("read the file");
    let tree = support::check(&text);
    if std::env::var_os("TX0_TREE").is_some() {
        println!("{}", tree.dump());
    }
    for error in tree.errors() {
        let line = text[..error.range.start as usize].split(|&b| b == b'\n').count();
        println!("{path}:{line}: {}", error.message);
    }
}

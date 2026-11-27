//! Prints the errors and, with `TX0_TREE`, the tree of each file in `TX0_FILE` (separated
//! by `:`), to look into a parse by hand. With `TX0_COUNT`, prints instead how many
//! methods and types each file declares, to compare with another count.
//!
//! ```text
//! TX0_FILE=Program.cs cargo test --test dump -- --ignored --nocapture
//! ```

mod support;

use tx0_csharp::kind::{
    CLASS_DECL, CONSTRUCTOR_DECL, ENUM_DECL, INTERFACE_DECL, LOCAL_FUNCTION, METHOD_DECL, RECORD_DECL,
    STRUCT_DECL,
};

#[test]
#[ignore = "needs TX0_FILE"]
fn dump() {
    let paths = std::env::var("TX0_FILE").expect("TX0_FILE names files");
    for path in paths.split(':').filter(|p| !p.is_empty()) {
        let text = std::fs::read(path).expect("read the file");
        let tree = support::check(&text);
        if std::env::var_os("TX0_COUNT").is_some() {
            let count = |kinds: &[tx0_syntax::SyntaxKind]| {
                tree.root().descendants().filter(|n| kinds.contains(&n.kind())).count()
            };
            let methods = count(&[METHOD_DECL, CONSTRUCTOR_DECL, LOCAL_FUNCTION]);
            let types = count(&[CLASS_DECL, STRUCT_DECL, INTERFACE_DECL, RECORD_DECL, ENUM_DECL]);
            println!("{path}\t{methods}\t{types}");
            continue;
        }
        if std::env::var_os("TX0_TREE").is_some() {
            println!("{}", tree.dump());
        }
        for error in tree.errors() {
            let line = text[..error.range.start as usize].split(|&b| b == b'\n').count();
            println!("{path}:{line}: {}", error.message);
        }
    }
}

#![allow(dead_code)]

pub(crate) mod generate;
pub(crate) mod python;

use tx0_syntax::SyntaxTree;
use tx0_testkit::Rng;

/// Parses and checks the invariants every tree must satisfy: structural validity and
/// printing back to the input.
pub(crate) fn check(text: &[u8]) -> SyntaxTree {
    let tree = tx0_python::parse(text);
    if let Err(error) = tree.validate() {
        panic!("invalid tree: {error}\n{}", String::from_utf8_lossy(text));
    }
    assert!(tree.print() == text, "the tree does not print back to the input");
    tree
}

pub(crate) fn error_list(tree: &SyntaxTree) -> String {
    tree.errors().iter().map(|error| error.to_string() + "\n").collect()
}

/// Bytes that matter to the lexer and parser, so that mutations hit interesting cases.
pub(crate) const ALPHABET: &[u8] = b"()[]{}:;,.=*@-+<>!~|&%/\"'#\\\n\r \t\x0c_aufbrtx09jeJE\xff\x00";

/// Damages text at the byte level: inserted, replaced, deleted and copied bytes, and
/// inserted fragments that start or end constructs.
pub(crate) fn mutate(rng: &mut Rng, text: &mut Vec<u8>) {
    const FRAGMENTS: [&str; 20] = [
        "def ",
        "class ",
        ":\n",
        "\n    ",
        "\n",
        "(",
        ")",
        "[",
        "]",
        "{",
        "}",
        "'",
        "\"\"\"",
        "f'{",
        "}'",
        "\\\n",
        "\t",
        "lambda ",
        "match x:\n",
        "case ",
    ];
    for _ in 0..=rng.below(4) {
        let at = rng.index(text.len() + 1);
        let random_byte = |rng: &mut Rng| {
            if rng.chance(1, 4) { u8::try_from(rng.below(256)).unwrap() } else { *rng.pick(ALPHABET) }
        };
        match rng.below(6) {
            0 => text.insert(at, random_byte(rng)),
            1 if at < text.len() => text[at] = random_byte(rng),
            2 => {
                let end = (at + rng.index(16)).min(text.len());
                text.drain(at..end);
            }
            3 => {
                let end = (at + rng.index(32)).min(text.len());
                let copy = text[at..end].to_vec();
                let to = rng.index(text.len() + 1);
                text.splice(to..to, copy);
            }
            4 => text.truncate(at),
            _ => {
                text.splice(at..at, rng.pick(&FRAGMENTS).bytes());
            }
        }
    }
}

/// Asserts that the text parses without errors and returns the tree.
pub(crate) fn check_clean(text: &str) -> SyntaxTree {
    let tree = check(text.as_bytes());
    assert!(tree.errors().is_empty(), "unexpected errors:\n{}in\n{text}", error_list(&tree));
    tree
}

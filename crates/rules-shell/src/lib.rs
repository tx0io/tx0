//! The shell pack: rules for sh and bash scripts: files named `.sh` or `.bash`, and files
//! without an extension whose first line runs sh, bash or dash, such as `#!/bin/sh`.
//!
//! The rules read one script at a time as a list of simple commands with the operators
//! between them (see [`script`]): what a command runs, which words it expands without
//! quotes, and whether its failure is checked.

use tx0_rule::LanguagePack;

mod rules;
mod script;

pub use rules::all as rules;

/// The shell pack with all its rules.
#[must_use]
pub fn pack() -> LanguagePack {
    pack_with(tx0_rule::Rules::lazy(rules::all))
}

/// The pack with only the given rules, for tests.
#[must_use]
pub fn pack_with(rules: impl Into<tx0_rule::Rules>) -> LanguagePack {
    LanguagePack {
        language: &tx0_shell::SHELL,
        extensions: &["sh", "bash", tx0_rule::FIRST_LINE],
        parse: tx0_shell::parse,
        // Scripts have no symbols that stay put; findings are told apart by their text.
        symbol: |_| String::new(),
        symbol_path: None,
        comments: tx0_rule::comments::HASH,
        skips,
        tests: tx0_rule::in_test_directory,
        generated: |_| false,
        imports: None,
        rules: rules.into(),
        summarize: None,
        recognizes: Some(tx0_shell::runs_sh),
        templated: None,
    }
}

/// Dependencies and templates that other tools turn into scripts.
fn skips(path: &str) -> bool {
    path.split('/').any(|part| part == "node_modules")
}

#[cfg(test)]
mod tests {
    use super::pack;

    #[test]
    fn scripts_by_extension() {
        let pack = pack();
        for path in ["install.sh", "scripts/build.bash", "a/b.sh"] {
            assert!(pack.handles(path), "{path}");
        }
        for path in ["a.zsh", "Dockerfile", "a.sh.tmpl", "node_modules/x/install.sh", "bash"] {
            assert!(!pack.handles(path), "{path}");
        }
    }

    #[test]
    fn scripts_by_first_line() {
        let pack = pack();
        for path in ["configure", "scripts/checkpatch", "hack/make"] {
            assert!(pack.takes_by_first_line(path), "{path}");
        }
        for path in ["install.sh", "a.py", ".bashrc", "node_modules/x/install", "scripts/"] {
            assert!(!pack.takes_by_first_line(path), "{path}");
        }
    }
}

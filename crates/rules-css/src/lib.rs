//! The CSS, SCSS and Less language packs: facts about a stylesheet and rules.
//!
//! The three dialects share the rules. A rule about what CSS itself accepts, such as an
//! unknown at-rule or function, runs on plain CSS only, since the preprocessors bring
//! their own; a rule about values leaves alone values that hold variables, interpolation or
//! functions of the preprocessor, whose result is not known from the source.

use tx0_css::Dialect;
use tx0_css::kind::{AT_KEYWORD, AT_RULE, PRELUDE, RULE, SELECTOR_LIST};
use tx0_rule::LanguagePack;
use tx0_syntax::{SyntaxNode, SyntaxTree};

pub(crate) mod data;
mod rules;
pub mod syntax;

pub use rules::all as rules;

/// The packs of the three dialects with all rules.
#[must_use]
pub fn packs() -> Vec<LanguagePack> {
    [Dialect::CSS, Dialect::SCSS, Dialect::LESS].into_iter().map(pack).collect()
}

/// The pack of a dialect with all rules.
#[must_use]
pub fn pack(dialect: Dialect) -> LanguagePack {
    pack_with(dialect, tx0_rule::Rules::lazy(rules::all))
}

type Parse = fn(&[u8]) -> SyntaxTree;

fn parse_css(text: &[u8]) -> SyntaxTree {
    tx0_css::parse(text, Dialect::CSS)
}

fn parse_scss(text: &[u8]) -> SyntaxTree {
    tx0_css::parse(text, Dialect::SCSS)
}

fn parse_less(text: &[u8]) -> SyntaxTree {
    tx0_css::parse(text, Dialect::LESS)
}

/// The pack of a dialect with only the given rules, for tests.
#[must_use]
pub fn pack_with(dialect: Dialect, rules: impl Into<tx0_rule::Rules>) -> LanguagePack {
    let (extensions, parse): (&'static [&'static str], Parse) = match dialect {
        Dialect::SCSS => (&["scss"], parse_scss),
        Dialect::LESS => (&["less"], parse_less),
        _ => (&["css"], parse_css),
    };
    LanguagePack {
        language: dialect.language(),
        extensions,
        parse,
        symbol,
        symbol_path: Some(SYMBOL),
        comment_body,
        skips,
        tests,
        generated,
        rules: rules.into(),
        summarize: None,
        recognizes: None,
        imports: None,
    }
}

/// The selectors and at-rules around a node, outermost first, joined with ` > `: the
/// rule a declaration is in, as `@media (min-width: 40em) > .card`. Whitespace is
/// collapsed, so reformatting keeps the symbol.
pub(crate) fn symbol(node: SyntaxNode<'_>) -> String {
    SYMBOL.of(node)
}

/// The symbol of [`symbol`] as a path, for findings to share its walks.
const SYMBOL: tx0_rule::SymbolPath = tx0_rule::SymbolPath { name: rule_name, separator: " > " };

/// The selectors of a rule, or the keyword and prelude of an at-rule.
fn rule_name(n: SyntaxNode<'_>) -> Option<String> {
    if n.kind() == RULE {
        n.child(SELECTOR_LIST).map(|s| collapse(s.text()))
    } else if n.kind() == AT_RULE {
        let keyword = n.child_token(AT_KEYWORD).map(|k| collapse(k.text())).unwrap_or_default();
        let prelude = n.child(PRELUDE).map(|p| collapse(p.text())).unwrap_or_default();
        Some(format!("{keyword} {prelude}").trim().to_owned())
    } else {
        None
    }
}

fn collapse(text: &[u8]) -> String {
    String::from_utf8_lossy(text).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn comment_body(comment: &str) -> &str {
    comment
        .strip_prefix("//")
        .or_else(|| comment.strip_prefix("/*").map(|c| c.strip_suffix("*/").unwrap_or(c)))
        .unwrap_or(comment)
}

/// Whether a path holds tests: the pack relies on no convention for it, so no file counts
/// as one.
fn tests(_path: &str) -> bool {
    false
}

/// Directories of copied packages and build output.
fn skips(path: &str) -> bool {
    path.split('/').any(|part| matches!(part, "node_modules" | "vendor" | "bower_components" | "third_party"))
}

/// Whether a stylesheet was written by a tool: minified, with lines of thousands of
/// characters, a `.min.css` copy by convention, or marked in a comment at the top.
fn generated(text: &str) -> bool {
    if text.lines().take(50).any(|line| line.len() > 2000) {
        return true;
    }
    let mut end = text.len().min(1024);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let head = &text[..end];
    head.contains("DO NOT EDIT")
        || head.contains("@generated")
        || head.to_ascii_lowercase().contains("this file is generated")
}

#[cfg(test)]
mod tests {
    use super::generated;

    #[test]
    fn generated_stylesheets() {
        assert!(generated(&format!("a{{color:red}}{}", "b{color:red}".repeat(300))));
        assert!(generated("/* DO NOT EDIT: built by gulp */\na { color: red; }\n"));
        assert!(!generated("/* Theme */\na { color: red; }\n"));
    }
}

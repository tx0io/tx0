use tx0_c::kind::DEFINE_DIRECTIVE;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::directives::{Define, Directives};

/// `#define bool int` or `#define private static`: a macro named like a keyword changes
/// what the keyword means for every line after it, headers of the C library included,
/// whose behaviour is then undefined.
///
/// The keywords of C and of C++ count; a definition in a branch of a conditional
/// directive, where it supplies a keyword an old compiler lacks, is left alone.
pub(crate) struct MacroNamedLikeKeyword(RuleInfo);

impl MacroNamedLikeKeyword {
    pub(crate) fn new() -> Self {
        Self(info(
            "macro-named-like-keyword",
            Tier::Strict,
            Level::Warning,
            &["smell", "cwe-710"],
            "a macro takes the name of a C keyword",
        ))
    }
}

impl Default for MacroNamedLikeKeyword {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MacroNamedLikeKeyword {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let directives = Directives::of(cx);
        let tree = cx.tree();
        let found: Vec<_> = directives
            .all
            .iter()
            .enumerate()
            .filter(|(i, id)| {
                tree.node(**id).kind() == DEFINE_DIRECTIVE
                    && directives.depth(*i) == guard_depth(&directives, tree)
            })
            .filter_map(|(_, id)| Define::of(tree.node(*id)))
            .filter(|d| KEYWORDS.contains(&d.name.text()))
            .collect();
        for define in found {
            let name = String::from_utf8_lossy(define.name.text()).into_owned();
            cx.report(define.node, format!("the macro `{name}` changes the meaning of a keyword")).emit();
        }
    }
}

/// The depth of the code of a file: one inside an include guard, none otherwise.
fn guard_depth(directives: &Directives, tree: &tx0_syntax::SyntaxTree) -> usize {
    let first =
        directives.all.iter().map(|id| tree.node(*id)).position(|n| n.kind() != tx0_c::kind::LINE_DIRECTIVE);
    let Some(first) = first else { return 0 };
    let opens = tree.node(directives.all[first]).kind() == tx0_c::kind::IFNDEF_DIRECTIVE;
    let last = directives.all.len() - 1;
    usize::from(opens && directives.end_of(first) == Some(last))
}

const KEYWORDS: &[&[u8]] = &[
    b"auto",
    b"break",
    b"case",
    b"char",
    b"const",
    b"continue",
    b"default",
    b"do",
    b"double",
    b"else",
    b"enum",
    b"extern",
    b"float",
    b"for",
    b"goto",
    b"if",
    b"inline",
    b"int",
    b"long",
    b"register",
    b"restrict",
    b"return",
    b"short",
    b"signed",
    b"sizeof",
    b"static",
    b"struct",
    b"switch",
    b"typedef",
    b"union",
    b"unsigned",
    b"void",
    b"volatile",
    b"while",
    b"bool",
    b"true",
    b"false",
    b"nullptr",
    b"class",
    b"private",
    b"public",
    b"protected",
    b"new",
    b"delete",
    b"this",
    b"template",
    b"virtual",
];

use tx0_c::kind::{DEFINE_DIRECTIVE, MACRO_BODY, MACRO_PARAMS, NAME};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `#define BUFFER_SIZE 512` in a source file, with `BUFFER_SIZE` mentioned nowhere else
/// in it: a macro of a source file is visible to that file only, so one that is never used
/// is dead and leaves a reader wondering what it was for.
///
/// Only source files count, not headers, and only macros defined after the last
/// `#include`, since one defined before it may configure what the header declares. The
/// name must occur nowhere else in the code of the file: not in code, other macros,
/// conditional directives or branches that are not read.
///
/// A macro that only names a constant, as `#define CTRL_RESET 0x04` or
/// `#define IRQ_MASK (BIT(3) | BIT(4))` do, is left alone: a list of them documents the
/// registers or the format a file works with, used or not.
pub(crate) struct UnusedMacro(RuleInfo);

impl UnusedMacro {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-macro",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a macro defined in a source file is never used in it",
        ))
    }
}

impl Default for UnusedMacro {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedMacro {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::has_extension(cx.path(), "c") {
            return;
        }
        // A macro defined before an `#include` may configure the header, as `_GNU_SOURCE`
        // and `PY_SSIZE_T_CLEAN` do.
        let last_include =
            cx.nodes_of(tx0_c::kind::INCLUDE_DIRECTIVE).last().map_or(0, |d| d.text_range().start);
        let defines: Vec<_> = cx
            .nodes_of(DEFINE_DIRECTIVE)
            .filter(|d| d.text_range().start > last_include)
            .filter(|d| !names_constant(*d))
            .filter_map(|d| d.child(NAME))
            .collect();
        if defines.is_empty() {
            return;
        }
        let mut names: Vec<&[u8]> = defines.iter().map(|n| n.text()).collect();
        names.sort_unstable();
        names.dedup();
        let counts = super::unused_label::uses(cx.tree(), &names);
        for name in defines {
            let Ok(index) = names.binary_search(&name.text()) else { continue };
            if counts[index] > 1 {
                continue;
            }
            let text = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(name, format!("the macro `{text}` is never used")).emit();
        }
    }
}

/// Whether an object-like macro expands to a constant: numbers, characters, operators and
/// names in capitals, which are constants or macros that build them, but no string, no
/// lowercase name, no statement and not nothing at all.
fn names_constant(define: tx0_syntax::SyntaxNode<'_>) -> bool {
    if define.child(MACRO_PARAMS).is_some() {
        return false;
    }
    let Some(body) = define.child(MACRO_BODY) else { return false };
    let mut any = false;
    for token in body.tokens() {
        let text = token.text();
        let Some(&first) = text.first() else { continue };
        any = true;
        let constant = if first.is_ascii_digit() || first == b'\'' {
            true
        } else if first.is_ascii_alphabetic() || first == b'_' {
            !text.iter().any(u8::is_ascii_lowercase)
        } else {
            !matches!(first, b'"' | b'{' | b'}' | b';' | b'=')
        };
        if !constant {
            return false;
        }
    }
    any
}

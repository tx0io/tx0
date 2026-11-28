use tx0_c::kind::{DECLARATION, INIT_DECLARATOR, SPECIFIERS, STATIC_KW, TRANSLATION_UNIT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{declarator_name, recovered};
use crate::types::declares_function;

/// `static int retries;` at the top level of a source file, with no other mention of
/// `retries` in the file: a variable with internal linkage that nothing reads or writes is
/// dead, often left over from a refactoring.
///
/// Only source files count, not headers. The name must occur nowhere else in the code of
/// the file, also not in macros or branches of conditional directives that are not read,
/// and the declaration must not say it may be unused. Files whose macros paste names with
/// `##`, or that include other files than headers, may name the variable in ways the file
/// does not show, and are left alone.
pub(crate) struct UnusedStaticVariable(RuleInfo);

impl UnusedStaticVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-static-variable",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a `static` variable at file scope is never used in its file",
        ))
    }
}

impl Default for UnusedStaticVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedStaticVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::has_extension(cx.path(), "c") || hidden_uses(cx) {
            return;
        }
        let mut found = Vec::new();
        for declaration in cx.nodes_of(DECLARATION) {
            if declaration.parent().is_none_or(|p| p.kind() != TRANSLATION_UNIT) || recovered(declaration) {
                continue;
            }
            let static_ = declaration
                .child(SPECIFIERS)
                .is_some_and(|s| s.child_tokens().any(|t| t.kind() == STATIC_KW));
            if !static_
                || cx.text_of(declaration).contains("unused")
                || cx.text_of(declaration).contains("used)")
            {
                continue;
            }
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                let Some(declarator) = init.first_child() else { continue };
                if declares_function(declarator) {
                    continue;
                }
                if let Some(name) = crate::syntax::declarator_name_node(declarator) {
                    found.push(name);
                }
            }
        }
        if found.is_empty() {
            return;
        }
        let mut names: Vec<&[u8]> = found.iter().map(|n| n.text()).collect();
        names.sort_unstable();
        names.dedup();
        let counts = super::unused_label::uses(cx.tree(), &names);
        for name in found {
            let Ok(index) = names.binary_search(&name.text()) else { continue };
            if counts[index] > 1 || declarator_name(name).is_none() {
                continue;
            }
            let text = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(name, format!("the static variable `{text}` is never used")).emit();
        }
    }
}

/// Whether a macro of the file pastes tokens with `##`, or the file includes something
/// other than a header, either of which can use a name without spelling it in the file.
fn hidden_uses(cx: &Context<'_>) -> bool {
    let pastes = cx
        .nodes_of(tx0_c::kind::DEFINE_DIRECTIVE)
        .any(|d| d.tokens().any(|t| t.kind() == tx0_c::kind::HASH2));
    let includes_code = cx.nodes_of(tx0_c::kind::INCLUDE_DIRECTIVE).any(|d| {
        d.child_tokens().any(|t| {
            (t.kind() == tx0_c::kind::STRING_LITERAL || t.kind() == tx0_c::kind::HEADER_NAME)
                && !t.text().ends_with(b".h\"")
                && !t.text().ends_with(b".h>")
        })
    });
    pastes || includes_code
}

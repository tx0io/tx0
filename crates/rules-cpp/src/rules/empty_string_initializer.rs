use tx0_cpp::kind::{ARG_LIST, DECLARATION, EQ, INIT_DECLARATOR, INITIALIZER_LIST, NAME};
use tx0_diagnostics::{Applicability, Edit, Span};

use crate::cxx::std_type;
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A `std::string` starts empty; `std::string s = "";` constructs it from a literal for the same
/// result. The fix removes the initializer.
pub(crate) struct EmptyStringInitializer(RuleInfo);

impl EmptyStringInitializer {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-string-initializer",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a `std::string` is initialized with `\"\"`, which the default constructor already gives",
        ))
    }
}

impl Default for EmptyStringInitializer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyStringInitializer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("\"\"") {
            return;
        }
        for declaration in cx.nodes_of(DECLARATION) {
            if std_type(cx, declaration.child(tx0_cpp::kind::SPECIFIERS), &["string"]).is_none() {
                continue;
            }
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                let Some(name) = init.first_child().filter(|d| d.kind() == NAME) else { continue };
                let (value, start) = if let Some(eq) = init.child_token(EQ) {
                    (
                        init.children().last(),
                        eq.prev_token().map_or(eq.text_range().start, |t| t.text_range().end),
                    )
                } else {
                    let list = init.children().find(|c| c.kind() == ARG_LIST || c.kind() == INITIALIZER_LIST);
                    let only = list.and_then(|l| {
                        let all: Vec<_> = l.children().collect();
                        (all.len() == 1).then(|| all[0])
                    });
                    (only, name.text_range().end)
                };
                let Some(value) =
                    value.map(unparen).filter(|v| v.kind() == tx0_cpp::kind::LITERAL && v.text() == b"\"\"")
                else {
                    continue;
                };
                let end = init.text_range().end;
                cx.report(value, "the string is initialized with `\"\"`, as it would be without")
                    .fix(
                        Applicability::Safe,
                        "remove the initializer",
                        vec![Edit { span: Span::new(start, end), replacement: String::new() }],
                    )
                    .emit();
            }
        }
    }
}

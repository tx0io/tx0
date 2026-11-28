use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_python::kind::{CLASS_DEF, IDENT};
use tx0_rule::{Context, Rule, Triggers};

use crate::naming::{Style, ignored};

use super::info_with;

/// PEP 8 writes class names in `PascalCase`, which sets them apart from functions and
/// variables, so that `Parser()` reads as making an object.
///
/// The style is set by the `style` parameter: `snake_case`, `PascalCase`, `camelCase`,
/// `UPPER_CASE`, or `any` to accept every name. Leading and trailing underscores are not part
/// of the style, and names with letters outside ASCII are not judged. Names that match one of
/// the `ignore` patterns, where `*` stands for any text, are left alone. Stubs are not checked,
/// since their names are those of the code they describe.
pub(crate) struct ClassNameStyle(RuleInfo);

impl ClassNameStyle {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "class-name-style",
            Tier::Strict,
            Level::Note,
            &["style"],
            "the name of a class does not follow the configured case style",
            &[
                (
                    "style",
                    ParamValue::String("PascalCase".to_owned()),
                    "the case style names follow: snake_case, PascalCase, camelCase, UPPER_CASE or any",
                ),
                ("ignore", ParamValue::List(vec![]), "names or patterns with `*` that are not checked"),
            ],
        ))
    }
}

impl Default for ClassNameStyle {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClassNameStyle {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::naming::is_stub(cx.path()) {
            return;
        }
        let Some(style) = Style::parse(cx.string("style")) else { return };
        let ignore = cx.list("ignore");
        for def in cx.nodes_of(CLASS_DEF) {
            let Some(name) = def.child_token(IDENT) else { continue };
            if style.matches(name.text()) || ignored(name.text(), ignore) {
                continue;
            }
            let text = String::from_utf8_lossy(name.text()).into_owned();
            let range = name.text_range();
            cx.report_span(
                Span::new(range.start, range.end),
                crate::symbol(def),
                format!("the class `{text}` is not written in {}", style.as_str()),
            )
            .emit();
        }
    }
}

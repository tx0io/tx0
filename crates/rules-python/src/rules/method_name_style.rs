use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_python::kind::{FUNCTION_DEF, IDENT};
use tx0_rule::{Context, Rule, Triggers};

use crate::defs::{decorator_names, enclosing_class};
use crate::naming::{Style, ignored};

use super::info_with;

/// Methods are written in `snake_case` by PEP 8, like functions. Methods marked `@override`
/// keep the name of the method they replace and are not checked, and neither are the hooks of
/// `unittest`, `ast.NodeVisitor`, docutils visitors and `http.server`, whose names the base
/// classes choose; the `ignore` parameter lists them by default.
///
/// The style is set by the `style` parameter: `snake_case`, `PascalCase`, `camelCase`,
/// `UPPER_CASE`, or `any` to accept every name. Leading and trailing underscores are not part
/// of the style, and names with letters outside ASCII are not judged. Names that match one of
/// the `ignore` patterns, where `*` stands for any text, are left alone. Stubs are not checked,
/// since their names are those of the code they describe.
pub(crate) struct MethodNameStyle(RuleInfo);

impl MethodNameStyle {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "method-name-style",
            Tier::Strict,
            Level::Note,
            &["style"],
            "the name of a method does not follow the configured case style",
            &[
                (
                    "style",
                    ParamValue::String("snake_case".to_owned()),
                    "the case style names follow: snake_case, PascalCase, camelCase, UPPER_CASE or any",
                ),
                (
                    "ignore",
                    ParamValue::List(vec![
                        "setUp*".to_owned(),
                        "tearDown*".to_owned(),
                        "asyncSetUp".to_owned(),
                        "asyncTearDown".to_owned(),
                        "visit*".to_owned(),
                        "depart*".to_owned(),
                        "do_*".to_owned(),
                        "assert*".to_owned(),
                    ]),
                    "names or patterns with `*` that are not checked",
                ),
            ],
        ))
    }
}

impl Default for MethodNameStyle {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MethodNameStyle {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::naming::is_stub(cx.path()) {
            return;
        }
        let Some(style) = Style::parse(cx.string("style")) else { return };
        let ignore = cx.list("ignore");
        for def in cx.nodes_of(FUNCTION_DEF) {
            if enclosing_class(def).is_none() || decorator_names(def).any(|d| d == b"override") {
                continue;
            }
            let Some(name) = def.child_token(IDENT) else { continue };
            if style.matches(name.text()) || ignored(name.text(), ignore) {
                continue;
            }
            let text = String::from_utf8_lossy(name.text()).into_owned();
            let range = name.text_range();
            cx.report_span(
                Span::new(range.start, range.end),
                crate::symbol(def),
                format!("the method `{text}` is not written in {}", style.as_str()),
            )
            .emit();
        }
    }
}

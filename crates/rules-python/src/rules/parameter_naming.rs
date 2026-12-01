use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_python::kind::{DOUBLE_STAR_PARAM, FUNCTION_DEF, IDENT, PARAM, PARAMETERS, STAR_PARAM};
use tx0_rule::{Context, Rule, Triggers};

use crate::defs::decorator_names;
use crate::naming::{Style, ignored};

use super::info_with;

/// Parameters are written in `snake_case` by PEP 8, and callers use their names in keyword
/// arguments. Names of one or two characters are left alone, and so are the parameters of
/// methods marked `@override`, which keep the names of the method they replace.
///
/// The style is set by the `style` parameter: `snake_case`, `PascalCase`, `camelCase`,
/// `UPPER_CASE`, or `any` to accept every name. Leading and trailing underscores are not part
/// of the style, and names with letters outside ASCII are not judged. Names that match one of
/// the `ignore` patterns, where `*` stands for any text, are left alone. Stubs are not checked,
/// since their names are those of the code they describe.
///
/// Migrations that Django wrote are left alone.
pub(crate) struct ParameterNaming(RuleInfo);

impl ParameterNaming {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "parameter-naming",
            Tier::All,
            Level::Note,
            &["style"],
            "a parameter's name does not follow the configured case style",
            &[
                (
                    "style",
                    ParamValue::String("snake_case".to_owned()),
                    "the case style names follow: snake_case, PascalCase, camelCase, UPPER_CASE or any",
                ),
                ("ignore", ParamValue::List(vec![]), "names or patterns with `*` that are not checked"),
            ],
        ))
    }
}

impl Default for ParameterNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ParameterNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::django_migration(cx) {
            return;
        }
        if crate::naming::is_stub(cx.path()) {
            return;
        }
        let Some(style) = Style::parse(cx.string("style")) else { return };
        let ignore = cx.list("ignore");
        for function in cx.nodes_of(FUNCTION_DEF) {
            if decorator_names(function).any(|d| d == b"override") {
                continue;
            }
            let Some(params) = function.child(PARAMETERS) else { continue };
            for param in
                params.children().filter(|p| [PARAM, STAR_PARAM, DOUBLE_STAR_PARAM].contains(&p.kind()))
            {
                let Some(name) = param.child_token(IDENT) else { continue };
                if name.text().len() <= 2 || style.matches(name.text()) || ignored(name.text(), ignore) {
                    continue;
                }
                let text = String::from_utf8_lossy(name.text()).into_owned();
                let range = name.text_range();
                cx.report_span(
                    Span::new(range.start, range.end),
                    crate::symbol(function),
                    format!("the parameter `{text}` is not written in {}", style.as_str()),
                )
                .emit();
            }
        }
    }
}

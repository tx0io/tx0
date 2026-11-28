use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_python::kind::{ANN_ASSIGN_STMT, ARG_LIST, ASSIGN_STMT, BLOCK, CLASS_DEF, NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use crate::naming::{Style, ignored};

use super::info_with;

/// Names assigned in a class body are fields or constants of the class. Fields follow the
/// style of the `style` parameter, `snake_case` by default, and constants are written in
/// `UPPER_CASE`; a name in either style passes. Enum members, which are often written as the
/// values they stand for, are not checked: classes whose bases end in `Enum`, `Flag` or
/// `Choices`.
///
/// The style is set by the `style` parameter: `snake_case`, `PascalCase`, `camelCase`,
/// `UPPER_CASE`, or `any` to accept every name. Leading and trailing underscores are not part
/// of the style, and names with letters outside ASCII are not judged. Names that match one of
/// the `ignore` patterns, where `*` stands for any text, are left alone. Stubs are not checked,
/// since their names are those of the code they describe.
pub(crate) struct ClassAttributeNameStyle(RuleInfo);

impl ClassAttributeNameStyle {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "class-attribute-name-style",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a name assigned in a class body follows neither the configured style nor `UPPER_CASE`",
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

impl Default for ClassAttributeNameStyle {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClassAttributeNameStyle {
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
        for class in cx.nodes_of(CLASS_DEF) {
            if is_enum(class) {
                continue;
            }
            let Some(body) = class.child(BLOCK) else { continue };
            for stmt in body.children() {
                let targets: Vec<SyntaxNode<'_>> = match stmt.kind() {
                    k if k == ASSIGN_STMT => {
                        let parts: Vec<_> = stmt.children().collect();
                        parts[..parts.len().saturating_sub(1)].to_vec()
                    }
                    k if k == ANN_ASSIGN_STMT => stmt.first_child().into_iter().collect(),
                    _ => continue,
                };
                for target in targets.into_iter().filter(|t| t.kind() == NAME) {
                    let name = target.text();
                    if style.matches(name) || Style::Upper.matches(name) || ignored(name, ignore) {
                        continue;
                    }
                    let text = String::from_utf8_lossy(name).into_owned();
                    let range = target.text_range();
                    cx.report_span(
                        Span::new(range.start, range.end),
                        crate::symbol(class),
                        format!(
                            "the class attribute `{text}` is written in neither {} nor UPPER_CASE",
                            style.as_str()
                        ),
                    )
                    .emit();
                }
            }
        }
    }
}

/// Whether a class looks like an enumeration: a base whose last name ends in `Enum`,
/// `Flag` or `Choices`.
fn is_enum(class: SyntaxNode<'_>) -> bool {
    class.child(ARG_LIST).is_some_and(|args| {
        args.children().any(|base| {
            let text = base.text();
            let last = text.rsplit(|&b| b == b'.').next().unwrap_or(text);
            last.ends_with(b"Enum") || last.ends_with(b"Flag") || last.ends_with(b"Choices")
        })
    })
}

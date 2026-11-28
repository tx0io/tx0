use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_python::kind::{ARG_LIST, CLASS_DEF, IDENT, KEYWORD_ARG};
use tx0_rule::{Context, Rule, Triggers};

use super::dataclass_mutable_default::is_dataclass;
use super::info;
use crate::api::qualified;
use crate::defs::decorators;
use crate::scope::Scopes;

/// `@dataclass class Color(Enum):`: an enum's members are made by the enum machinery from
/// the class body, and the `__init__`, `__eq__` and `__repr__` that `dataclass` writes
/// replace the enum's own, so members compare and print differently from what either
/// class promises and some definitions fail. Since Python 3.12 the documentation says
/// not to combine them.
pub(crate) struct EnumWithGeneratedMethods(RuleInfo);

impl EnumWithGeneratedMethods {
    pub(crate) fn new() -> Self {
        Self(info(
            "enum-with-generated-methods",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "generated `__init__`, `__eq__` and `__repr__` replace those of an `Enum` subclass",
        ))
    }
}

impl Default for EnumWithGeneratedMethods {
    fn default() -> Self {
        Self::new()
    }
}

const ENUMS: &[&str] = &["enum.Enum", "enum.IntEnum", "enum.StrEnum", "enum.Flag", "enum.IntFlag"];

impl Rule for EnumWithGeneratedMethods {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for class in cx.nodes_of(CLASS_DEF) {
            let Some(bases) = class.child(ARG_LIST) else { continue };
            if decorators(class).next().is_none() {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let enum_base = bases
                .children()
                .filter(|b| b.kind() != KEYWORD_ARG)
                .find_map(|b| qualified(scopes, b).filter(|q| ENUMS.contains(&q.as_str())));
            let Some(base) = enum_base else { continue };
            if !is_dataclass(scopes, class) {
                continue;
            }
            let range = class
                .child_token(IDENT)
                .map_or_else(|| class.text_range(), tx0_syntax::SyntaxToken::text_range);
            cx.report_span(
                Span::new(range.start, range.end),
                crate::symbol(class),
                format!("this class derives from `{base}` and is also a dataclass, whose methods replace the enum's"),
            )
            .emit();
        }
    }
}

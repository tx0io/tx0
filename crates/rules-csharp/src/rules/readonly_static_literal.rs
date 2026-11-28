use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    FIELD_DECL, LITERAL, NAME, NULL_KW, PROTECTED_KW, PUBLIC_KW, READONLY_KW, STATIC_KW, VAR_DECLARATOR,
};
use tx0_rule::{Context, Rule};

use crate::syntax::{has_modifier, name_text};
use crate::types::{type_child, type_text};

use super::info;

/// A `const` is folded into the code that uses it; a `static readonly` field is read from
/// memory on every use and keeps the JIT from treating the value as a constant. For a
/// literal of a built-in type, `const` says the same and runs faster. Public fields are left
/// alone, since changing a public `const` requires recompiling every caller.
pub(crate) struct ReadonlyStaticLiteral(RuleInfo);

impl ReadonlyStaticLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "readonly-static-literal",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a `static readonly` field of a primitive type or `string` is initialized with a literal and could be `const`",
        ))
    }
}

impl Default for ReadonlyStaticLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReadonlyStaticLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for field in cx.nodes_of(FIELD_DECL) {
            if !(has_modifier(field, STATIC_KW) && has_modifier(field, READONLY_KW))
                || has_modifier(field, PUBLIC_KW)
                || has_modifier(field, PROTECTED_KW)
            {
                continue;
            }
            let Some(ty) = type_child(field).map(type_text) else { continue };
            if !PRIMITIVES.contains(&ty.as_str()) {
                continue;
            }
            for declarator in field.children().filter(|d| d.kind() == VAR_DECLARATOR) {
                let literal = declarator
                    .children()
                    .any(|c| c.kind() == LITERAL && c.first_token().is_some_and(|t| t.kind() != NULL_KW));
                if literal {
                    let name = name_text(declarator);
                    cx.report(
                        declarator.child(NAME).unwrap_or(declarator),
                        format!("`{name}` is `static readonly` with a literal value"),
                    )
                    .note("make it `const`")
                    .emit();
                }
            }
        }
    }
}

const PRIMITIVES: [&str; 13] = [
    "int", "long", "short", "byte", "uint", "ulong", "ushort", "sbyte", "char", "bool", "double", "float",
    "string",
];

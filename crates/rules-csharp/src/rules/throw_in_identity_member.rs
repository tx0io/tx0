use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    CONSTRUCTOR_DECL, CONVERSION_DECL, EQ2, IMPLICIT_KW, METHOD_DECL, NEQ, OBJECT_CREATION, OPERATOR_DECL,
    STATIC_KW, THROW_EXPR, THROW_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{enclosing_body, has_modifier, name_text, report_token};
use crate::types::{type_child, type_text};

use super::info;

/// Some members are called by code that does not expect them to fail: collections call
/// `Equals` and `GetHashCode` on every lookup, debuggers and loggers call `ToString`, `using`
/// calls `Dispose` while another exception may be on its way, an implicit conversion is
/// invisible at the call site, and an exception in a static constructor makes the whole type
/// unusable for the rest of the process. The rule reports `throw new ...`;
/// `NotImplementedException` and `NotSupportedException` are left alone, since they mark a
/// member that is not written yet or not offered, and so are rethrows, `throw null` in
/// reference assemblies and throws of helper calls that mark unreachable code.
pub(crate) struct ThrowInIdentityMember(RuleInfo);

impl ThrowInIdentityMember {
    pub(crate) fn new() -> Self {
        Self(info(
            "throw-in-identity-member",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`Equals`, `GetHashCode`, `ToString`, `Dispose`, an equality operator, an implicit conversion or a static constructor throws",
        ))
    }
}

impl Default for ThrowInIdentityMember {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThrowInIdentityMember {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["throw"]) {
            return;
        }
        for kind in [THROW_STMT, THROW_EXPR] {
            for throw in cx.nodes_of(kind) {
                let Some(member) = enclosing_body(throw) else { continue };
                let Some(what) = special(member) else { continue };
                let thrown = throw
                    .first_child()
                    .filter(|c| c.kind() == OBJECT_CREATION)
                    .and_then(type_child)
                    .map(type_text);
                let Some(thrown) = thrown else { continue };
                if thrown.ends_with("NotImplementedException") || thrown.ends_with("NotSupportedException") {
                    continue;
                }
                let Some(keyword) = throw.first_token() else { continue };
                report_token(cx, keyword, throw, format!("{what} throws")).emit();
            }
        }
    }
}

/// What a member is, if it is one that is not expected to throw.
fn special(member: SyntaxNode<'_>) -> Option<String> {
    let kind = member.kind();
    if kind == METHOD_DECL {
        let name = name_text(member);
        let params = member
            .child(tx0_csharp::kind::PARAM_LIST)
            .map_or(0, |l| l.children().filter(|p| p.kind() == tx0_csharp::kind::PARAM).count());
        let fits = match name.as_str() {
            "Equals" => params == 1 && type_child(member).map(type_text).as_deref() == Some("bool"),
            "GetHashCode" | "ToString" | "Dispose" => params == 0,
            _ => false,
        };
        return fits.then(|| format!("`{name}`"));
    }
    if kind == OPERATOR_DECL && member.child_tokens().any(|t| t.kind() == EQ2 || t.kind() == NEQ) {
        return Some("an equality operator".to_owned());
    }
    if kind == CONVERSION_DECL && member.child_tokens().any(|t| t.kind() == IMPLICIT_KW) {
        return Some("an implicit conversion".to_owned());
    }
    if kind == CONSTRUCTOR_DECL && has_modifier(member, STATIC_KW) {
        return Some("a static constructor".to_owned());
    }
    None
}

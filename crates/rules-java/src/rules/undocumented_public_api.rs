use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{
    CLASS_BODY, CONSTRUCTOR_DECL, DOC_COMMENT, ENUM_BODY, FIELD_DECL, LINE_COMMENT, METHOD_DECL, NAME,
    PUBLIC_KW, SOURCE_FILE,
};
use tx0_syntax::SyntaxNode;

use super::local_types::TYPE_DECLS;
use crate::decl;

/// What a public member promises is part of the API; without a documentation comment,
/// callers learn it from the code, and the code can change.
///
/// Reported is a public class, interface, enum, record, method, constructor or field of a
/// public top-level type, or of a public type nested in one, without a `/** */` or `///`
/// comment before it. Methods marked `@Override` inherit their documentation and are left
/// alone.
pub(crate) struct UndocumentedPublicApi(RuleInfo);

impl UndocumentedPublicApi {
    pub(crate) fn new() -> Self {
        Self(info(
            "public-member-without-doc",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a public declaration that callers can see carries no `/** */` or `///` comment",
        ))
    }
}

impl Default for UndocumentedPublicApi {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UndocumentedPublicApi {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        let kinds = [METHOD_DECL, CONSTRUCTOR_DECL, FIELD_DECL];
        for kind in TYPE_DECLS.iter().copied().chain(kinds) {
            for node in cx.nodes_of(kind) {
                if !decl::has_modifier(node, PUBLIC_KW) || decl::annotated(node, "Override") {
                    continue;
                }
                if !public_chain(node) || documented(node) {
                    continue;
                }
                let name = if kind == FIELD_DECL {
                    node.children()
                        .find(|c| c.kind() == tx0_java::kind::DECLARATOR)
                        .and_then(|d| d.child(NAME))
                } else {
                    node.child(NAME)
                };
                found.push(name.unwrap_or(node));
            }
        }
        found.sort_by_key(|n| n.id());
        for name in found {
            cx.report(name, "this public declaration has no documentation comment").emit();
        }
    }
}

/// Whether every type around a declaration is public, up to the top level.
fn public_chain(node: SyntaxNode<'_>) -> bool {
    let mut current = node;
    loop {
        let Some(body) = current.parent() else { return true };
        if body.kind() == SOURCE_FILE {
            return true;
        }
        if body.kind() != CLASS_BODY && body.kind() != ENUM_BODY {
            return false;
        }
        let Some(owner) = body.parent().filter(|o| TYPE_DECLS.contains(&o.kind())) else { return false };
        let interface = owner.kind() == tx0_java::kind::INTERFACE_DECL;
        if !decl::has_modifier(owner, PUBLIC_KW) && !interface {
            return false;
        }
        current = owner;
    }
}

/// Whether a documentation comment stands before a declaration.
fn documented(node: SyntaxNode<'_>) -> bool {
    let Some(first) = node.first_token() else { return false };
    first
        .leading_trivia()
        .any(|p| p.kind() == DOC_COMMENT || (p.kind() == LINE_COMMENT && p.text().starts_with(b"///")))
}

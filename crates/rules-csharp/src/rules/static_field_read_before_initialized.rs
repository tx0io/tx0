use std::collections::HashMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ANONYMOUS_METHOD, ASSIGN_EXPR, CLASS_DECL, CONST_KW, FIELD_DECL, IDENT, LAMBDA_EXPR, LOCAL_FUNCTION,
    NAME, NAME_REF, QUERY_EXPR, RECORD_DECL, STATIC_KW, STRUCT_DECL, SUBPATTERN, VAR_DECLARATOR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{has_modifier, has_word_modifier, members, name};

/// Static field initializers run in the order the fields are written. An initializer that
/// reads a static field declared further down sees that field's default value, `null` or
/// zero, not the value its own initializer gives it: `static readonly int A = B + 1;` before
/// `static readonly int B = 5;` sets `A` to 1. Constants are left alone, as they are not
/// fields that need initializing, and so are reads inside lambdas, which run later, and
/// partial types, whose parts have no defined order. Each field read too early is reported
/// once, at its first read.
pub(crate) struct StaticFieldReadBeforeInitialized(RuleInfo);

impl StaticFieldReadBeforeInitialized {
    pub(crate) fn new() -> Self {
        Self(info(
            "static-field-read-before-initialized",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a static field initializer reads a static field that is initialized further down, so it sees the default value",
        ))
    }
}

impl Default for StaticFieldReadBeforeInitialized {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StaticFieldReadBeforeInitialized {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [CLASS_DECL, STRUCT_DECL, RECORD_DECL] {
            for ty in cx.nodes_of(kind) {
                if has_word_modifier(ty, "partial") {
                    continue;
                }
                // The static fields with an initializer, in the order they are written.
                let declarators: Vec<SyntaxNode<'_>> = members(ty)
                    .filter(|m| {
                        m.kind() == FIELD_DECL && has_modifier(*m, STATIC_KW) && !has_modifier(*m, CONST_KW)
                    })
                    .flat_map(|f| f.children().filter(|d| d.kind() == VAR_DECLARATOR))
                    .filter(|d| d.children().any(|c| c.kind() != NAME))
                    .collect();
                if declarators.len() < 2 {
                    continue;
                }
                let mut positions: HashMap<&[u8], usize> = HashMap::new();
                for (i, declarator) in declarators.iter().enumerate() {
                    if let Some(n) = name(*declarator) {
                        positions.entry(n).or_insert(i);
                    }
                }
                // Each field read too early is reported once, at its first read.
                let mut reported = vec![false; declarators.len()];
                for (i, declarator) in declarators.iter().enumerate() {
                    let Some(value) = declarator.children().filter(|c| c.kind() != NAME).last() else {
                        continue;
                    };
                    for read in value.descendants().filter(|n| n.kind() == NAME_REF) {
                        let Some(ident) = read.child_token(IDENT) else { continue };
                        let Some(&at) = positions.get(ident.text()).filter(|at| **at > i && !reported[**at])
                        else {
                            continue;
                        };
                        let target = declarators[at];
                        if deferred(read, *declarator)
                            || in_nameof(read)
                            || names_member(read)
                            || names_type(read, target)
                        {
                            continue;
                        }
                        reported[at] = true;
                        let read_name = String::from_utf8_lossy(ident.text()).into_owned();
                        cx.report(read, format!("`{read_name}` is read before its initializer below has run"))
                            .label(target, "initialized here, later")
                            .note("static fields are initialized in the order they are written; move this field below the one it reads")
                            .emit();
                    }
                }
            }
        }
    }
}

/// Whether a node is in a lambda, anonymous method, local function or query within `root`, which
/// runs later.
fn deferred(node: SyntaxNode<'_>, root: SyntaxNode<'_>) -> bool {
    node.ancestors()
        .take_while(|a| a.id() != root.id())
        .any(|a| [LAMBDA_EXPR, ANONYMOUS_METHOD, LOCAL_FUNCTION, QUERY_EXPR].contains(&a.kind()))
}

/// Whether a name is assigned rather than read, as the target of an assignment or the member
/// an object initializer, a `with` expression or an anonymous object sets, or the member a
/// property pattern tests.
fn names_member(read: SyntaxNode<'_>) -> bool {
    let Some(parent) = read.parent() else { return false };
    // `static int a = b = 5;` assigns `b`, it does not read it.
    if parent.kind() == ASSIGN_EXPR && parent.first_child().is_some_and(|c| c.id() == read.id()) {
        return true;
    }
    parent.kind() == SUBPATTERN && parent.first_child().is_some_and(|c| c.id() == read.id())
}

/// Whether a name is the argument of `nameof`, which reads nothing.
fn in_nameof(node: SyntaxNode<'_>) -> bool {
    node.ancestors().take(4).any(|a| {
        a.kind() == tx0_csharp::kind::INVOCATION_EXPR
            && a.first_child().is_some_and(|c| c.kind() == NAME_REF && c.text() == b"nameof")
    })
}

/// Whether `Name.Member` may name the type rather than the field: a field whose type has
/// the field's own name, as in `static readonly Color Color`, before a member access.
fn names_type(read: SyntaxNode<'_>, declarator: SyntaxNode<'_>) -> bool {
    let receiver = read.parent().is_some_and(|p| {
        p.kind() == tx0_csharp::kind::MEMBER_ACCESS && p.first_child().is_some_and(|c| c.id() == read.id())
    });
    receiver
        && declarator
            .parent()
            .and_then(crate::types::type_child)
            .is_some_and(|t| crate::types::type_text(t).as_bytes() == read.text())
}

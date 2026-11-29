use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARRAY_EXPR, DECLARATOR, FOR_OF_STMT, INDEX_EXPR, MEMBER_EXPR, NAME, NEW_EXPR};

use super::info;
use crate::scope::{Access, Scopes, Target};
use crate::syntax::{arguments, callee, member, unparen};

/// A local collection created empty and never filled gives nothing to a loop and
/// `undefined` to every lookup. The code that should fill it is missing, or another
/// variable was meant.
///
/// Reported are reads of local `const` variables initialized with `[]`, `new Set()` or
/// `new Map()` that are never passed anywhere, assigned, or used as the object of a method
/// that adds elements.
pub(crate) struct ReadOfEmptyCollection(RuleInfo);

impl ReadOfEmptyCollection {
    pub(crate) fn new() -> Self {
        Self(info(
            "read-of-empty-collection",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an array, set or map that stays empty is read or iterated",
        ))
    }
}

impl Default for ReadOfEmptyCollection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReadOfEmptyCollection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for declarator in cx.nodes_of(DECLARATOR) {
            let Some(name) = declarator.first_child().filter(|n| n.kind() == NAME) else { continue };
            let Some(value) = declarator.children().last().map(unparen).filter(|v| *v != name) else {
                continue;
            };
            let empty = (value.kind() == ARRAY_EXPR && value.children().next().is_none())
                || (value.kind() == NEW_EXPR
                    && callee(value).is_some_and(|c| matches!(c.text(), b"Set" | b"Map"))
                    && arguments(value).is_empty());
            if !empty || declarator.parent().is_none_or(|d| d.child_token(tx0_ts::kind::CONST_KW).is_none()) {
                continue;
            }
            if declarator
                .parent()
                .and_then(tx0_syntax::SyntaxNode::parent)
                .is_some_and(|p| p.kind() == tx0_ts::kind::SOURCE_FILE)
            {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Target::Variable(var) = scopes.resolve(name) else { continue };
            let mut reads = Vec::new();
            let mut filled = false;
            for reference in scopes.references(var).filter(|r| r.access != Access::Declaration) {
                let node = reference.token.parent();
                let parent = node.parent();
                let read = match parent {
                    Some(p) if p.kind() == MEMBER_EXPR => member(p).is_some_and(|(_, m)| {
                        matches!(
                            m,
                            "length"
                                | "size"
                                | "forEach"
                                | "map"
                                | "filter"
                                | "find"
                                | "get"
                                | "has"
                                | "includes"
                                | "some"
                                | "every"
                                | "reduce"
                                | "join"
                                | "indexOf"
                                | "keys"
                                | "values"
                                | "entries"
                        )
                    }),
                    Some(p) if p.kind() == FOR_OF_STMT => true,
                    Some(p) if p.kind() == INDEX_EXPR => {
                        p.first_child() == Some(node) && crate::scope::access(p) == Access::Read
                    }
                    _ => false,
                };
                if read {
                    reads.push(node);
                } else {
                    filled = true;
                    break;
                }
            }
            if let (false, Some(first)) = (filled, reads.first()) {
                cx.report(*first, format!("`{}` is always empty here", String::from_utf8_lossy(name.text())))
                    .emit();
            }
        }
    }
}

use tx0_cpp::kind::{ASSIGN_EXPR, BINARY_EXPR, FIELD_EXPR, FUNCTION_DEF, INDEX_EXPR, NAME_REF, PARAM};

use crate::cxx::{HEAVY, MemberCall, body, by_value, std_type};
use crate::facts::name_of;
use crate::scope::{DeclKind, Scopes};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A `std::string`, `std::vector`, map or set passed by value is copied at each call. When the
/// function only reads it, `const T &` avoids the copy; when it keeps a copy, taking by value
/// and moving is right, and the rule leaves such parameters alone. Uses counted as reads are
/// calls of `size`, `empty`, `find` and other members that do not change the object,
/// comparisons, output with `<<`, and subscripts that are not assigned.
pub(crate) struct HeavyParameterCopied(RuleInfo);

impl HeavyParameterCopied {
    pub(crate) fn new() -> Self {
        Self(info(
            "heavy-parameter-copied",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a string or container parameter is taken by value and only read, so every call copies it for nothing",
        ))
    }
}

impl Default for HeavyParameterCopied {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HeavyParameterCopied {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const READS: [&[u8]; 22] = [
            b"size",
            b"empty",
            b"length",
            b"c_str",
            b"data",
            b"begin",
            b"end",
            b"cbegin",
            b"cend",
            b"find",
            b"count",
            b"contains",
            b"at",
            b"front",
            b"back",
            b"substr",
            b"compare",
            b"starts_with",
            b"ends_with",
            b"rfind",
            b"find_first_of",
            b"find_last_of",
        ];
        let scopes = Scopes::of(cx);
        for param in cx.nodes_of(PARAM) {
            let Some(kind) = std_type(cx, param.child(tx0_cpp::kind::SPECIFIERS), &HEAVY) else { continue };
            if kind == "function" {
                continue;
            }
            let Some(def) = param
                .parent()
                .and_then(tx0_syntax::SyntaxNode::parent)
                .and_then(tx0_syntax::SyntaxNode::parent)
                .filter(|d| d.kind() == FUNCTION_DEF)
            else {
                continue;
            };
            let Some(block) = body(def) else { continue };
            let uses: Vec<_> = block
                .descendants()
                .filter(|n| n.kind() == NAME_REF)
                .filter(|n| {
                    scopes
                        .decl_of(*n)
                        .is_some_and(|d| d.node == param && d.kind == DeclKind::Parameter && by_value(&d))
                })
                .collect();
            if uses.is_empty() || block.descendants().any(|n| n.kind() == tx0_cpp::kind::MACRO_ARG) {
                continue;
            }
            let read_only = uses.iter().all(|u| {
                let Some(parent) = u.parent() else { return false };
                match parent.kind() {
                    k if k == FIELD_EXPR => {
                        parent.parent().and_then(MemberCall::of).is_some_and(|c| READS.contains(&c.name))
                    }
                    k if k == BINARY_EXPR => crate::syntax::operation(parent).is_some_and(|o| {
                        [
                            tx0_cpp::kind::EQ2,
                            tx0_cpp::kind::NEQ,
                            tx0_cpp::kind::LT,
                            tx0_cpp::kind::GT,
                            tx0_cpp::kind::LT_EQ,
                            tx0_cpp::kind::GT_EQ,
                        ]
                        .contains(&o.op())
                            || (o.op() == tx0_cpp::kind::LT2 && o.right == *u)
                    }),
                    k if k == INDEX_EXPR => {
                        parent.first_child() == Some(*u)
                            && parent
                                .parent()
                                .is_none_or(|g| g.kind() != ASSIGN_EXPR || g.first_child() != Some(parent))
                    }
                    _ => false,
                }
            });
            if !read_only {
                continue;
            }
            let Some(decl) = scopes.decl_of(uses[0]) else { continue };
            let name = name_of(decl.name);
            cx.report(param, format!("`{name}` is a `std::{kind}` copied at each call and only read"))
                .note("take it as `const` reference")
                .emit();
        }
    }
}

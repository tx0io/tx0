use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BINARY_EXPR, FIELD_ACCESS, METHOD_CALL, METHOD_DECL, NAME_TOKENS, THIS_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::decl;
use crate::scope::{Scopes, VarKind};
use crate::syntax::{Call, operation, recovered, unparen};

/// `return width == other.height && height == other.height;` in `equals` compares a field
/// of this object with a different field of the other one, so two equal objects can be
/// reported unequal and unequal ones equal. It is almost always a copy and paste slip.
///
/// Reported, inside `equals(Object)`, is a comparison with `==`, `!=`, `equals`,
/// `Objects.equals`, `Arrays.equals` or `compare` between an instance field of this class, read
/// plainly or through `this`, and a field of another name read from another object, when
/// the class declares both fields. A comparison that also appears the other way round, as
/// in the `equals` of an unordered pair, is left alone.
pub(crate) struct EqualsCrossedFields(RuleInfo);

impl EqualsCrossedFields {
    pub(crate) fn new() -> Self {
        Self(info(
            "equals-swapped-fields",
            Tier::Default,
            Level::Error,
            &["bug"],
            "equals compares a field of this object with a differently named field of the other",
        ))
    }
}

impl Default for EqualsCrossedFields {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EqualsCrossedFields {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            if !decl::is_method(method, "equals", 1) {
                continue;
            }
            let Some(class) = decl::owner_type(method) else { continue };
            let Some(body) = decl::body(method) else { continue };
            let mut pairs: Vec<(SyntaxNode<'_>, Vec<u8>, Vec<u8>)> = Vec::new();
            for node in body.descendants() {
                let operands = if node.kind() == BINARY_EXPR {
                    operation(node)
                        .filter(|op| op.operator == "==" || op.operator == "!=")
                        .map(|op| (op.left, op.right))
                } else if node.kind() == METHOD_CALL {
                    Call::of(node).and_then(|call| {
                        let args: Vec<_> = call.arguments().collect();
                        if call.named("equals") && args.len() == 1 {
                            call.receiver.map(|r| (r, args[0]))
                        } else if (call.named("equals") || call.named("compare") || call.named("deepEquals"))
                            && args.len() == 2
                            && call.receiver.is_some()
                        {
                            Some((args[0], args[1]))
                        } else {
                            None
                        }
                    })
                } else {
                    None
                };
                let Some((a, b)) = operands else { continue };
                let (own, other) = match (own_field(&scopes, class, a), other_field(&scopes, b)) {
                    (Some(own), Some(other)) => (own, other),
                    _ => match (own_field(&scopes, class, b), other_field(&scopes, a)) {
                        (Some(own), Some(other)) => (own, other),
                        _ => continue,
                    },
                };
                pairs.push((node, own, other));
            }
            for (node, own, other) in &pairs {
                if own == other || scopes.member(class, other).is_none() {
                    continue;
                }
                let mirrored = pairs.iter().any(|(_, o, t)| o == other && t == own);
                if !mirrored && !recovered(*node) {
                    found.push((*node, own.clone(), other.clone()));
                }
            }
        }
        for (node, own, other) in found {
            let own = String::from_utf8_lossy(&own);
            let other = String::from_utf8_lossy(&other);
            cx.report(node, format!("`{own}` of this object is compared with `{other}` of the other"))
                .note("`equals` usually compares each field with the same field of the other object")
                .emit();
        }
    }
}

/// The name of a field of `class` that an expression reads from this object.
fn own_field(scopes: &Scopes<'_>, class: SyntaxNode<'_>, expr: SyntaxNode<'_>) -> Option<Vec<u8>> {
    let var = scopes.variable_of(unparen(expr))?;
    let instance = !var.has_modifier(tx0_java::kind::STATIC_KW);
    (var.kind == VarKind::Field && var.owner == Some(class) && instance).then(|| var.name.text().to_vec())
}

/// The name of a field read from another object: `other.name`, where `other` is a local
/// variable or parameter.
fn other_field(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> Option<Vec<u8>> {
    let expr = unparen(expr);
    if expr.kind() != FIELD_ACCESS {
        return None;
    }
    let receiver = unparen(expr.first_child()?);
    if receiver.kind() == THIS_EXPR {
        return None;
    }
    let var = scopes.variable_of(receiver)?;
    if var.kind.is_member() {
        return None;
    }
    let name = expr.last_token().filter(|t| NAME_TOKENS.contains(t.kind()))?;
    Some(name.text().to_vec())
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ASSIGN_EXPR, EXPR_STMT, METHOD_DECL, NAME, RETURN_STMT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::decl::{body, name, owner_type, parameters};
use crate::scope::{Scopes, VarKind};
use crate::syntax::{operation, unparen};

/// `getWidth() { return height; }` or `setWidth(int w) { this.height = w; }` in a class that
/// has a `width` field reads or writes the wrong field, typically after copying the
/// accessor of another field. Callers get or change the wrong value with no error.
///
/// Reported are getters and setters whose whole body returns or assigns a field of the
/// class other than the one their name says, when the class declares an instance field of
/// that name. A field whose name contains the property, as `lastWidth` for `getWidth`, is
/// taken as a deliberate stand-in, and static fields are left alone.
pub(crate) struct AccessorWrongField(RuleInfo);

impl AccessorWrongField {
    pub(crate) fn new() -> Self {
        Self(info(
            "accessor-wrong-field",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a getter or setter reads or writes a different field than the one its name says",
        ))
    }
}

impl Default for AccessorWrongField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AccessorWrongField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for method in cx.nodes_of(METHOD_DECL) {
            let Some(method_name) = name(method).map(|n| String::from_utf8_lossy(n).into_owned()) else {
                continue;
            };
            let params = parameters(method).len();
            let (property, getter) = if let Some(p) = method_name.strip_prefix("get").filter(|_| params == 0)
            {
                (p, true)
            } else if let Some(p) = method_name.strip_prefix("is").filter(|_| params == 0) {
                (p, true)
            } else if let Some(p) = method_name.strip_prefix("set").filter(|_| params == 1) {
                (p, false)
            } else {
                continue;
            };
            if property.is_empty() || !property.starts_with(|c: char| c.is_ascii_uppercase()) {
                continue;
            }
            let Some(block) = body(method) else { continue };
            let mut statements = block.children();
            let (Some(only), None) = (statements.next(), statements.next()) else { continue };
            let Some(target) = accessed(only, getter) else { continue };
            let Some(field) = scopes.variable_of(target).filter(|v| v.kind == VarKind::Field) else {
                continue;
            };
            let Some(class) = owner_type(method) else { continue };
            if field.owner != Some(class) {
                continue;
            }
            let field_name = String::from_utf8_lossy(field.name.text()).into_owned();
            // `lastWidth` or `widthView` for `getWidth` is a deliberate stand-in.
            let related = field_name.to_ascii_lowercase().contains(&property.to_ascii_lowercase());
            if field_name.eq_ignore_ascii_case(property)
                || related
                || field.has_modifier(tx0_java::kind::STATIC_KW)
            {
                continue;
            }
            let expected = scopes
                .variables()
                .filter(|v| v.kind == VarKind::Field && v.owner == Some(class))
                .filter(|v| !v.has_modifier(tx0_java::kind::STATIC_KW))
                .find(|v| String::from_utf8_lossy(v.name.text()).eq_ignore_ascii_case(property));
            let Some(expected) = expected else { continue };
            let Some(name_node) = method.child(NAME) else { continue };
            let verb = if getter { "returns" } else { "sets" };
            let wanted = String::from_utf8_lossy(expected.name.text()).into_owned();
            cx.report(name_node, format!("`{method_name}` {verb} `{field_name}`, not `{wanted}`"))
                .label(target, "the field used")
                .emit();
        }
    }
}

/// The field a getter returns, or a setter assigns, as its only statement.
fn accessed(stmt: SyntaxNode<'_>, getter: bool) -> Option<SyntaxNode<'_>> {
    if getter {
        return (stmt.kind() == RETURN_STMT).then(|| stmt.first_child().map(unparen)).flatten();
    }
    let expr = stmt.first_child().filter(|_| stmt.kind() == EXPR_STMT)?;
    if expr.kind() != ASSIGN_EXPR {
        return None;
    }
    operation(expr).filter(|op| op.operator == "=").map(|op| unparen(op.left))
}

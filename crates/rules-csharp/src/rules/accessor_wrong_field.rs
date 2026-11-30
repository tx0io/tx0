use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ACCESSOR, ACCESSOR_LIST, ARROW_BODY, ASSIGN_EXPR, BLOCK, CLASS_DECL, EXPR_STMT, FIELD_DECL, IDENT,
    MEMBER_ACCESS, NAME_REF, PAREN_EXPR, PROPERTY_DECL, RECORD_DECL, RETURN_STMT, STATIC_KW, STRUCT_DECL,
    THIS_EXPR, VAR_DECLARATOR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{has_modifier, members, name_text, operation, unparen};

/// `public int Width { get { return _height; } }` in a class that has a `_width` field reads
/// the wrong field, typically after the property was copied from another one; callers get or
/// change the wrong value with no error.
///
/// Reported are `get` and `set` accessors whose whole body returns or assigns a field of the
/// type other than the one the property is named after, when the type declares a field of
/// that name (compared without `_`, `m_` or `s_` and without case). A field whose name
/// contains the property's, as `_lastWidth` for `Width`, is taken as a deliberate stand-in.
/// To keep to copies, the field used must be the field of another property of the type, and
/// the property's own field must not be read elsewhere in the type, for a getter, or
/// assigned elsewhere, for a setter: a field that nothing else reads is the one the getter
/// was meant to return. Static fields and properties are left alone.
pub(crate) struct AccessorWrongField(RuleInfo);

impl AccessorWrongField {
    pub(crate) fn new() -> Self {
        Self(info(
            "accessor-wrong-field",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a property accessor reads or writes another field than the one the property is named after",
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

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [CLASS_DECL, STRUCT_DECL, RECORD_DECL] {
            for ty in cx.nodes_of(kind) {
                let fields: Vec<String> = members(ty)
                    .filter(|m| m.kind() == FIELD_DECL && !has_modifier(*m, STATIC_KW))
                    .flat_map(|f| f.children().filter(|d| d.kind() == VAR_DECLARATOR))
                    .map(name_text)
                    .collect();
                if fields.len() < 2 {
                    continue;
                }
                let properties: Vec<String> = members(ty)
                    .filter(|m| m.kind() == PROPERTY_DECL)
                    .map(|p| normalized(&name_text(p)))
                    .collect();
                for property in members(ty).filter(|m| m.kind() == PROPERTY_DECL) {
                    if has_modifier(property, STATIC_KW) {
                        continue;
                    }
                    let wanted = normalized(&name_text(property));
                    let Some(own) = fields.iter().find(|f| normalized(f) == wanted) else { continue };
                    for accessor in property.child(ACCESSOR_LIST).into_iter().flat_map(SyntaxNode::children) {
                        if accessor.kind() != ACCESSOR {
                            continue;
                        }
                        let Some(word) = accessor.child_tokens().find(|t| t.kind() == IDENT) else {
                            continue;
                        };
                        let getter = match word.text() {
                            b"get" => true,
                            b"set" | b"init" => false,
                            _ => continue,
                        };
                        let Some(target) = accessed(accessor, getter) else { continue };
                        let used = String::from_utf8_lossy(target.1).into_owned();
                        if !fields.contains(&used) || &used == own || normalized(&used).contains(&wanted) {
                            continue;
                        }
                        // The field used must belong to another property, and the property's own
                        // field must not be read (by a getter) or written (by a setter) elsewhere.
                        if !properties.contains(&normalized(&used))
                            || used_elsewhere(ty, accessor, own.as_bytes(), getter)
                        {
                            continue;
                        }
                        let verb = if getter { "returns" } else { "assigns" };
                        let word = String::from_utf8_lossy(word.text()).into_owned();
                        let message =
                            format!("the `{word}` of `{}` {verb} `{used}`, not `{own}`", name_text(property));
                        cx.report(target.0, message)
                            .note("an accessor copied from another property may still use that property's field")
                            .emit();
                    }
                }
            }
        }
    }
}

/// A field name without its prefix and case: `width` for `_width`, `m_Width` and `Width`.
fn normalized(name: &str) -> String {
    let name = name.strip_prefix("m_").or_else(|| name.strip_prefix("s_")).unwrap_or(name);
    name.chars().filter(|c| *c != '_').flat_map(char::to_lowercase).collect()
}

/// The field a getter returns or a setter assigns `value` to, when that is its whole body:
/// the node and the field's name.
fn accessed(accessor: SyntaxNode<'_>, getter: bool) -> Option<(SyntaxNode<'_>, &[u8])> {
    let expr = if let Some(arrow) = accessor.child(ARROW_BODY) {
        arrow.first_child()?
    } else {
        let block = accessor.child(BLOCK)?;
        let mut stmts = block.children();
        let stmt = stmts.next()?;
        if stmts.next().is_some() {
            return None;
        }
        if getter && stmt.kind() == RETURN_STMT || !getter && stmt.kind() == EXPR_STMT {
            stmt.first_child()?
        } else {
            return None;
        }
    };
    let expr = unparen(expr);
    let field = if getter {
        expr
    } else {
        if expr.kind() != ASSIGN_EXPR {
            return None;
        }
        let op = operation(expr).filter(|op| op.operator == "=")?;
        let value = unparen(op.right);
        if value.kind() != NAME_REF || value.text() != b"value" {
            return None;
        }
        unparen(op.left)
    };
    field_name(field).map(|name| (field, name))
}

/// The name of a field written as `name` or `this.name`.
fn field_name(expr: SyntaxNode<'_>) -> Option<&[u8]> {
    if expr.kind() == NAME_REF && expr.children().next().is_none() {
        return Some(expr.child_token(IDENT)?.text());
    }
    if expr.kind() == MEMBER_ACCESS && expr.first_child().is_some_and(|c| c.kind() == THIS_EXPR) {
        return Some(expr.child_tokens().filter(|t| t.kind() == IDENT).last()?.text());
    }
    None
}

/// Whether the type uses a field outside one accessor: reads it, or with `write` assigns it.
fn used_elsewhere(ty: SyntaxNode<'_>, accessor: SyntaxNode<'_>, field: &[u8], read: bool) -> bool {
    let inside = |n: SyntaxNode<'_>| n.ancestors().any(|a| a.id() == accessor.id());
    ty.descendants().filter(|n| n.kind() == NAME_REF || n.kind() == MEMBER_ACCESS).any(|n| {
        let names_field = if n.kind() == NAME_REF {
            n.children().next().is_none() && n.child_token(IDENT).is_some_and(|t| t.text() == field)
        } else {
            field_name(n) == Some(field) && n.first_child().is_some_and(|c| c.kind() == THIS_EXPR)
        };
        if !names_field || inside(n) {
            return false;
        }
        // `this.x` is seen once, as the member access; the `this` in it is no name of a field.
        let mut node = n;
        while let Some(parent) = node.parent().filter(|p| p.kind() == PAREN_EXPR) {
            node = parent;
        }
        let assigned = node.parent().is_some_and(|p| {
            p.kind() == ASSIGN_EXPR
                && p.first_child().is_some_and(|l| l.id() == node.id())
                && operation(p).is_some_and(|op| op.operator == "=")
        });
        if read { !assigned } else { assigned }
    })
}

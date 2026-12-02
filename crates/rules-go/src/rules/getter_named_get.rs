use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    FIELD_DECL, FUNC_DECL, IDENT, INTERFACE_TYPE, METHOD_ELEM, PARAM_DECL, PARAM_LIST, POINTER_TYPE,
    RECEIVER, RESULT, STRUCT_TYPE, TYPE_NAME, TYPE_SPEC,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;

/// `func (u *User) GetName() string`: Go names a getter after what it returns, as
/// `u.Name()`, and keeps the `Set` prefix for setters. The `Get` prefix only lengthens
/// every call.
///
/// Reported are exported methods named `Get` followed by an upper-case letter that take no
/// parameters and return one result. Code generated from protocol buffers, which uses the
/// prefix, is skipped as generated code. So are names that an interface of the file
/// declares, which the method may be there to satisfy, and names whose shorter form is
/// already a field or method of the receiver's type.
pub(crate) struct GetterNamedGet(RuleInfo);

impl GetterNamedGet {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "getter-named-get",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a getter method is named with the prefix `Get`",
        );
        info.version = 2;
        Self(info)
    }
}

impl Default for GetterNamedGet {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GetterNamedGet {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has(") Get") {
            return;
        }
        let root = cx.tree().root();
        // Names an interface of the file asks for: renaming would break the implementation.
        let required: Vec<&[u8]> = root
            .descendants()
            .filter(|n| n.kind() == INTERFACE_TYPE)
            .flat_map(SyntaxNode::children)
            .filter(|m| m.kind() == METHOD_ELEM)
            .filter_map(|m| m.child_token(IDENT).map(tx0_syntax::SyntaxToken::text))
            .collect();
        for method in cx.nodes_of(FUNC_DECL) {
            let Some(receiver) = method.child(RECEIVER) else { continue };
            let Some(name) = method.child_token(IDENT) else { continue };
            let text = name.text();
            if text.len() < 4 || !text.starts_with(b"Get") || !text[3].is_ascii_uppercase() {
                continue;
            }
            let params = method
                .child(PARAM_LIST)
                .map_or(0, |l| l.children().filter(|c| c.kind() == PARAM_DECL).count());
            let results = method.child(RESULT).map_or(0, |r| {
                let decls = r.children().filter(|c| c.kind() == PARAM_DECL).count();
                if decls == 0 { 1 } else { decls }
            });
            if params != 0 || results != 1 {
                continue;
            }
            if required.contains(&text) || taken(root, receiver, &text[3..]) {
                continue;
            }
            let range = name.text_range();
            let shown = String::from_utf8_lossy(&text[3..]).into_owned();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(method),
                format!("a getter is named after what it returns, as `{shown}`"),
            )
            .emit();
        }
    }
}

/// Whether the receiver's type, declared in this file, already has a field or a method
/// with the name `short`.
fn taken(root: SyntaxNode<'_>, receiver: SyntaxNode<'_>, short: &[u8]) -> bool {
    let Some(ty) = receiver.children().find(|c| c.kind() == PARAM_DECL).and_then(|d| d.children().last())
    else {
        return false;
    };
    let ty = if ty.kind() == POINTER_TYPE { ty.first_child().unwrap_or(ty) } else { ty };
    let Some(type_name) = (ty.kind() == TYPE_NAME).then(|| ty.child_token(IDENT)).flatten() else {
        return false;
    };
    let type_name = type_name.text();
    let field = root.descendants().filter(|n| n.kind() == TYPE_SPEC).any(|spec| {
        spec.child_token(IDENT).is_some_and(|t| t.text() == type_name)
            && spec.children().filter(|c| c.kind() == STRUCT_TYPE).flat_map(SyntaxNode::children).any(|f| {
                f.kind() == FIELD_DECL && f.child_tokens().any(|t| t.kind() == IDENT && t.text() == short)
            })
    });
    field
        || root.children().filter(|n| n.kind() == FUNC_DECL).any(|m| {
            m.child_token(IDENT).is_some_and(|t| t.text() == short)
                && m.child(RECEIVER).is_some_and(|r| {
                    r.descendants()
                        .filter(|n| n.kind() == TYPE_NAME)
                        .any(|n| n.child_token(IDENT).is_some_and(|t| t.text() == type_name))
                })
        })
}

use tx0_cpp::kind::{
    ASSIGN_EXPR, CLASS_SPEC, CTOR_INITIALIZER, DELETE_EXPR, DESTRUCTOR_NAME, EQ, FUNCTION_DEF,
    MEM_INITIALIZER, NAME, NAME_REF, NEW_EXPR, QUALIFIED_NAME,
};

use crate::cxx::{
    body, class_name, declarator_name, function_declarator, is_array_delete, is_array_new, last_name,
    owner_is,
};
use crate::syntax::{operation, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// The constructors of the class allocate the member in one form and the destructor frees it in
/// the other, which is undefined behaviour. The rule looks at members that every constructor
/// of the class in the file allocates with the same form.
pub(crate) struct MemberDeleteFormMismatch(RuleInfo);

impl MemberDeleteFormMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "member-delete-form-mismatch",
            Tier::Default,
            Level::Error,
            &["bug", "cwe-762"],
            "a destructor frees a member made with `new[]` using `delete`, or one made with `new` using `delete[]`",
        ))
    }
}

impl Default for MemberDeleteFormMismatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MemberDeleteFormMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("delete") || !cx.text().contains("new") {
            return;
        }
        for class in cx.nodes_of(CLASS_SPEC) {
            let Some(name) = class_name(class) else { continue };
            let mut forms: Vec<(Vec<u8>, bool, tx0_syntax::SyntaxNode<'_>)> = Vec::new();
            let mut destructors = Vec::new();
            for def in cx.nodes_of(FUNCTION_DEF) {
                let Some(declared) = function_declarator(def).and_then(declarator_name) else { continue };
                let inside = def.parent().is_some_and(|p| p.parent() == Some(class));
                let outside = declared.kind() == QUALIFIED_NAME && owner_is(declared, name);
                if !(inside || outside) {
                    continue;
                }
                let (last, destructor) = last_name(declared).unwrap_or((b"", false));
                if destructor || declared.kind() == DESTRUCTOR_NAME {
                    destructors.push(def);
                    continue;
                }
                if last != name {
                    continue;
                }
                if let Some(list) = def.child(CTOR_INITIALIZER) {
                    for init in list.children().filter(|c| c.kind() == MEM_INITIALIZER) {
                        let Some(member) = init.first_child().filter(|c| c.kind() == NAME_REF) else {
                            continue;
                        };
                        let value = init.children().nth(1).and_then(|a| a.children().next()).map(unparen);
                        if let Some(new) = value.filter(|v| v.kind() == NEW_EXPR) {
                            forms.push((member.text().to_vec(), is_array_new(new), new));
                        }
                    }
                }
                if let Some(block) = body(def) {
                    for assign in block.descendants().filter(|n| n.kind() == ASSIGN_EXPR) {
                        let Some(op) = operation(assign).filter(|o| o.op() == EQ) else { continue };
                        let target = unparen(op.left);
                        let member = if target.kind() == NAME_REF {
                            target
                        } else if target.kind() == tx0_cpp::kind::FIELD_EXPR
                            && target.first_child().is_some_and(|o| o.kind() == tx0_cpp::kind::THIS_EXPR)
                        {
                            match target.children().nth(1).filter(|m| m.kind() == NAME) {
                                Some(m) => m,
                                None => continue,
                            }
                        } else {
                            continue;
                        };
                        let value = unparen(op.right);
                        if value.kind() == NEW_EXPR {
                            forms.push((member.text().to_vec(), is_array_new(value), value));
                        }
                    }
                }
            }
            let mut found = Vec::new();
            for destructor in destructors {
                let Some(block) = body(destructor) else { continue };
                for delete in block.descendants().filter(|n| n.kind() == DELETE_EXPR) {
                    let Some(operand) = delete.children().last().map(unparen) else { continue };
                    let member = match operand.kind() {
                        k if k == NAME_REF => operand.text(),
                        k if k == tx0_cpp::kind::FIELD_EXPR
                            && operand
                                .first_child()
                                .is_some_and(|o| o.kind() == tx0_cpp::kind::THIS_EXPR) =>
                        {
                            operand.children().nth(1).map_or(b"".as_slice(), |m| m.text())
                        }
                        _ => continue,
                    };
                    let allocations: Vec<_> =
                        forms.iter().filter(|(m, _, _)| m.as_slice() == member).collect();
                    let Some(first) = allocations.first() else { continue };
                    let array = first.1;
                    if allocations.iter().any(|a| a.1 != array) || is_array_delete(delete) == array {
                        continue;
                    }
                    found.push((delete, first.2, array, String::from_utf8_lossy(member).into_owned()));
                }
            }
            for (delete, allocation, array, member) in found {
                let (made, freed) = if array { ("new[]", "delete") } else { ("new", "delete[]") };
                cx.report(
                    delete,
                    format!("the member `{member}` is made with `{made}` and freed with `{freed}`"),
                )
                .label(allocation, "allocated here")
                .emit();
            }
        }
    }
}

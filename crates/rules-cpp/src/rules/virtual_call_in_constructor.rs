use tx0_cpp::kind::{
    CALL_EXPR, CLASS_SPEC, DESTRUCTOR_NAME, FIELD_EXPR, FUNCTION_DEF, LAMBDA_EXPR, NAME, NAME_REF,
    QUALIFIED_NAME, THIS_EXPR,
};

use crate::cxx::{body, class_members, class_name, declarator_name, function_declarator, last_name};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// While a constructor or destructor runs, the object has the dynamic type of the class being
/// built or torn down, so a virtual call dispatches to that class's version and not to an
/// override in a derived class; for a pure virtual function the call is undefined. The rule
/// looks at constructors and destructors defined in the class body or in the same file.
pub(crate) struct VirtualCallInConstructor(RuleInfo);

impl VirtualCallInConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "virtual-call-in-constructor",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a constructor or destructor calls a virtual function of its class, which runs the class's own version and never an override",
        ))
    }
}

impl Default for VirtualCallInConstructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VirtualCallInConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("virtual") {
            return;
        }
        for class in cx.nodes_of(CLASS_SPEC) {
            let Some(name) = class_name(class) else { continue };
            let members = class_members(class);
            let virtuals: Vec<&[u8]> = members
                .iter()
                .filter(|m| m.is_virtual())
                .filter_map(|m| {
                    m.name()
                        .filter(|n| n.kind() == NAME)
                        .and_then(tx0_syntax::SyntaxNode::first_token)
                        .map(tx0_syntax::SyntaxToken::text)
                })
                .collect();
            if virtuals.is_empty() {
                continue;
            }
            let structors = cx.nodes_of(FUNCTION_DEF).filter(|def| {
                let Some(declared) = function_declarator(*def).and_then(declarator_name) else {
                    return false;
                };
                let inside = def.parent().is_some_and(|p| p.parent() == Some(class));
                let outside = declared.kind() == QUALIFIED_NAME && crate::cxx::owner_is(declared, name);
                let (last, destructor) = last_name(declared).unwrap_or((b"", false));
                (inside || outside) && (destructor || declared.kind() == DESTRUCTOR_NAME || last == name)
            });
            for def in structors.collect::<Vec<_>>() {
                let Some(block) = body(def) else { continue };
                for call in block.descendants().filter(|n| n.kind() == CALL_EXPR) {
                    if call.ancestors().take_while(|a| *a != block).any(|a| a.kind() == LAMBDA_EXPR) {
                        continue;
                    }
                    let Some(target) = call.first_child() else { continue };
                    let named = match target.kind() {
                        k if k == NAME_REF => target.first_token().map(tx0_syntax::SyntaxToken::text),
                        k if k == FIELD_EXPR
                            && target.first_child().is_some_and(|o| o.kind() == THIS_EXPR) =>
                        {
                            target
                                .children()
                                .nth(1)
                                .and_then(tx0_syntax::SyntaxNode::first_token)
                                .map(tx0_syntax::SyntaxToken::text)
                        }
                        _ => None,
                    };
                    let Some(function) = named.filter(|c| virtuals.contains(c)) else { continue };
                    let function = String::from_utf8_lossy(function);
                    cx.report(call, format!("the virtual function `{function}` is called while the object is built or destroyed"))
                        .note("the call never reaches an override in a derived class; call a non-virtual helper instead")
                        .emit();
                }
            }
        }
    }
}

use tx0_cpp::kind::{
    CLASS_SPEC, CTOR_INITIALIZER, FUNCTION_DEF, INIT_DECLARATOR, MEM_INITIALIZER, NAME_REF, QUALIFIED_NAME,
};

use crate::cxx::{class_members, class_name, declarator_name, function_declarator};
use crate::syntax::declarator_name as name_token;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Members are initialized in the order of their declarations in the class, whatever the
/// order of the initializer list. When the list reads differently, an initializer that uses
/// another member may read it before it has a value.
pub(crate) struct MemberInitializerOrder(RuleInfo);

impl MemberInitializerOrder {
    pub(crate) fn new() -> Self {
        Self(info(
            "member-initializer-order",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the member initializers of a constructor are written in another order than the members are declared, which is the order that runs",
        ))
    }
}

impl Default for MemberInitializerOrder {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MemberInitializerOrder {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(':') {
            return;
        }
        for class in cx.nodes_of(CLASS_SPEC) {
            let Some(name) = class_name(class) else { continue };
            let fields: Vec<&[u8]> = class_members(class)
                .iter()
                .filter(|m| m.is_data())
                .flat_map(|m| m.node.children().filter(|c| c.kind() == INIT_DECLARATOR))
                .filter_map(|init| init.first_child().and_then(name_token).map(tx0_syntax::SyntaxToken::text))
                .collect();
            if fields.len() < 2 || crate::cxx::has_macro_members(class) {
                continue;
            }
            for def in cx.nodes_of(FUNCTION_DEF) {
                let Some(initializers) = def.child(CTOR_INITIALIZER) else { continue };
                let Some(declared) = function_declarator(def).and_then(declarator_name) else { continue };
                let inside = def.parent().is_some_and(|p| p.parent() == Some(class));
                let outside = declared.kind() == QUALIFIED_NAME && crate::cxx::owner_is(declared, name);
                if !(inside || outside) {
                    continue;
                }
                let mut last: Option<(usize, &[u8])> = None;
                for init in initializers.children().filter(|c| c.kind() == MEM_INITIALIZER) {
                    let Some(member) =
                        init.first_child().filter(|c| c.kind() == NAME_REF).map(tx0_syntax::SyntaxNode::text)
                    else {
                        continue;
                    };
                    let Some(index) = fields.iter().position(|f| *f == member) else { continue };
                    if let Some((previous, before)) = last
                        && index < previous
                    {
                        let (member, before) =
                            (String::from_utf8_lossy(member), String::from_utf8_lossy(before));
                        cx.report(init, format!("`{member}` is initialized after `{before}` here but before it in fact"))
                                .note("members are initialized in the order of their declarations; write the list in that order")
                                .emit();
                        break;
                    }
                    last = Some((index, member));
                }
            }
        }
    }
}

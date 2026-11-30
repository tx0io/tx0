use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{ARG_LIST, EQ, INIT_DECLARATOR, INITIALIZER_LIST, MEM_INITIALIZER, NAME_REF};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::facts::name_of;
use crate::scope::{Scopes, Target};
use crate::syntax::unparen;

/// `int count = count;` or, in a constructor, `Buffer(int n) : size_(size_) {}`: a
/// variable's scope starts at its declarator, so the initializer reads the new variable,
/// whose value is still indeterminate, and not one of the same name further out. In the
/// initializer list of a constructor a name that no parameter declares is the member
/// itself, so the member is initialized from its own indeterminate value; usually a
/// parameter was meant.
///
/// For a member, the initializer must be the member's name alone, and no parameter, local
/// or other name of the file may be declared with it, so that it can only be the member.
pub(crate) struct SelfInitialization(RuleInfo);

impl SelfInitialization {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-initialization",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-457"],
            "a variable is initialized with its own value, which is indeterminate at that point",
        ))
    }
}

impl Default for SelfInitialization {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelfInitialization {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for init in cx.nodes_of(INIT_DECLARATOR) {
            let value = if init.child_token(EQ).is_some() {
                init.children().last().map(unparen)
            } else {
                init.children().find(|c| c.kind() == ARG_LIST || c.kind() == INITIALIZER_LIST).and_then(only)
            };
            let Some(value) = value.filter(|v| v.kind() == NAME_REF) else { continue };
            let Some(decl) = scopes.decl_of(value) else { continue };
            if decl.node != init || !as_written(&scopes, init) {
                continue;
            }
            cx.report(
                value,
                format!("`{}` is initialized with itself, before it has a value", name_of(decl.name)),
            )
            .emit();
        }
        for init in cx.nodes_of(MEM_INITIALIZER) {
            let Some(member) = init.first_child().filter(|c| c.kind() == NAME_REF) else { continue };
            let Some(value) = init.children().nth(1).and_then(only).filter(|v| v.kind() == NAME_REF) else {
                continue;
            };
            let name = member.text();
            if value.text() != name
                || scopes.mentions(name)
                || scopes.resolve(value) != Target::Unknown
                || init.child_token(tx0_cpp::kind::DOT3).is_some()
                || parameter_named(init, name)
                || !as_written(&scopes, init)
            {
                continue;
            }
            let shown = String::from_utf8_lossy(name);
            cx.report(
                value,
                format!("the member `{shown}` is initialized with itself, before it has a value"),
            )
            .note("a name that no parameter declares refers to the member here")
            .emit();
        }
    }
}

/// Whether a parameter of the constructor that holds a member initializer is spelled with
/// the name, in any part of its declaration: the scopes do not resolve every form of
/// declarator, as `V T::*member`, or parameters of types declared elsewhere.
fn parameter_named(init: SyntaxNode<'_>, name: &[u8]) -> bool {
    // The initializer list belongs to the definition right above it; anything else is a
    // parse around code the parser did not understand.
    let Some(list) = init.parent().filter(|p| p.kind() == tx0_cpp::kind::CTOR_INITIALIZER) else {
        return true;
    };
    let Some(function) = list.parent().filter(|f| f.kind() == tx0_cpp::kind::FUNCTION_DEF) else {
        return true;
    };
    let Some(declarator) = crate::cxx::function_declarator(function) else { return true };
    // The tokens of the whole list: a parameter of a type the file does not declare may be
    // read as the argument of a macro.
    declarator.child(tx0_cpp::kind::PARAM_LIST).is_none_or(|l| l.tokens().any(|t| t.text() == name))
}

/// The one expression in parentheses or braces, `(x)` or `{x}`.
fn only(list: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    match crate::cxx::arguments(list)?.as_slice() {
        [one] => Some(unparen(*one)),
        _ => None,
    }
}

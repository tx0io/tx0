use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    AMP, ANONYMOUS_METHOD, ARG, ASSIGN_EXPR, CLASS_DECL, CONST_KW, CONSTRUCTOR_DECL, FIELD_DECL, INTERNAL_KW,
    LAMBDA_EXPR, LOCAL_FUNCTION, MEMBER_ACCESS, MINUS2, NAME, NAME_REF, OUT_KW, PLUS2, POSTFIX_EXPR,
    PREFIX_EXPR, PROTECTED_KW, PUBLIC_KW, READONLY_KW, REF_KW, THIS_EXPR, VAR_DECLARATOR, VOLATILE_KW,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{attributes, has_modifier, has_word_modifier, members, unparen};

use super::info;

/// `readonly` documents and enforces that a field keeps the value it got when the object was
/// built, which makes the class easier to reason about. The rule reports private fields of
/// classes that nothing outside the constructors assigns, increments or passes by `ref`.
/// Fields of partial classes and structs, and fields with attributes, are left alone.
pub(crate) struct FieldCouldBeReadonly(RuleInfo);

impl FieldCouldBeReadonly {
    pub(crate) fn new() -> Self {
        Self(info(
            "field-could-be-readonly",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a private field is assigned only in its declaration or in constructors and could be `readonly`",
        ))
    }
}

impl Default for FieldCouldBeReadonly {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FieldCouldBeReadonly {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_DECL) {
            if has_word_modifier(class, "partial") {
                continue;
            }
            let mut written: Option<Vec<&[u8]>> = None;
            for field in members(class).filter(|m| m.kind() == FIELD_DECL) {
                if [READONLY_KW, CONST_KW, VOLATILE_KW, PUBLIC_KW, PROTECTED_KW, INTERNAL_KW]
                    .iter()
                    .any(|k| has_modifier(field, *k))
                    || !attributes(field).is_empty()
                {
                    continue;
                }
                for declarator in field.children().filter(|d| d.kind() == VAR_DECLARATOR) {
                    let Some(name) = declarator.child(NAME) else { continue };
                    let written = written.get_or_insert_with(|| written_names(class));
                    if written.binary_search(&name.text()).is_ok() {
                        continue;
                    }
                    let shown = String::from_utf8_lossy(name.text()).into_owned();
                    cx.report(
                        name,
                        format!("`{shown}` is never assigned after construction and could be `readonly`"),
                    )
                    .emit();
                }
            }
        }
    }
}

/// The names that code of the class may change outside its constructors: targets of
/// assignments, increments and `ref` or `out` arguments, as simple names or after `this.`,
/// and in constructors only inside lambdas and local functions, which may run later.
fn written_names(class: SyntaxNode<'_>) -> Vec<&[u8]> {
    let mut names = Vec::new();
    for node in class.descendants() {
        let kind = node.kind();
        let target = if kind == ASSIGN_EXPR {
            node.first_child()
        } else if kind == PREFIX_EXPR || kind == POSTFIX_EXPR {
            let changes =
                node.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2 || t.kind() == AMP);
            if changes { node.first_child() } else { None }
        } else if kind == ARG {
            let by_reference = node.child_tokens().any(|t| t.kind() == REF_KW || t.kind() == OUT_KW);
            if by_reference { node.first_child() } else { None }
        } else {
            None
        };
        let Some(target) = target.map(unparen) else { continue };
        let name = if target.kind() == NAME_REF {
            target.text()
        } else if target.kind() == MEMBER_ACCESS
            && target.first_child().is_some_and(|c| c.kind() == THIS_EXPR)
        {
            match target.child_tokens().last() {
                Some(t) => t.text(),
                None => continue,
            }
        } else {
            continue;
        };
        let in_constructor = node.ancestors().any(|a| a.kind() == CONSTRUCTOR_DECL);
        let deferred = node
            .ancestors()
            .take_while(|a| a.kind() != CONSTRUCTOR_DECL)
            .any(|a| [LAMBDA_EXPR, ANONYMOUS_METHOD, LOCAL_FUNCTION].contains(&a.kind()));
        if !in_constructor || deferred {
            names.push(name);
        }
    }
    names.sort_unstable();
    names.dedup();
    names
}

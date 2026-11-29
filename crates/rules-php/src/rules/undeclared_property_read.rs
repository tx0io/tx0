use tx0_php::kind::*;
use tx0_rule::Context;

use crate::classes::classes;
use crate::syntax::variable_name;

rule! {
    /// `return $this->totl;` in a class that neither declares nor assigns a property
    /// `totl`: reading it gives `null` with a warning, and it is usually a typo of a
    /// declared name. Only classes whose members are all in the file are checked, and
    /// reads inside `isset`, `empty` and on the left of `??` are left alone.
    UndeclaredPropertyRead,
    "undeclared-property-read",
    Default,
    Error,
    ["bug"],
    "a property is read on `$this` that the class never declares or assigns",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("$this->") {
        return;
    }
    let classes = classes(cx);
    let mut assigned: Vec<(tx0_syntax::NodeId, String)> = Vec::new();
    let mut reads = Vec::new();
    for fetch in cx.nodes_of(PROPERTY_FETCH) {
        if fetch.first_child().and_then(variable_name) != Some("this") {
            continue;
        }
        let Some(member) = fetch.child_tokens().last().filter(|t| t.kind() == IDENT) else { continue };
        let name = String::from_utf8_lossy(member.text()).into_owned();
        if crate::classes::rebindable(fetch) {
            continue;
        }
        let Some(class) = classes.around(fetch) else { continue };
        if !matches!(class.kind, CLASS_DECL | ANON_CLASS)
            || !class.closed()
            || class.property(&name).is_some()
        {
            continue;
        }
        // Writes, references and checks: the target of an assignment, through any
        // indexing, an argument that may be taken by reference, isset and the like.
        let mut node = fetch;
        let mut written = false;
        while let Some(parent) = node.parent() {
            match parent.kind() {
                INDEX_EXPR | PAREN_EXPR if parent.first_child() == Some(node) => node = parent,
                ASSIGN_EXPR if parent.first_child() == Some(node) => {
                    written = true;
                    break;
                }
                ARG_LIST | ISSET_EXPR | EMPTY_EXPR | UNSET_STMT | FOREACH_STMT | POSTFIX_EXPR
                | ARRAY_ELEMENT => {
                    written = true;
                    break;
                }
                BINARY_EXPR => {
                    written = parent.child_tokens().next().is_some_and(|t| t.kind() == QUESTION2)
                        && parent.first_child() == Some(node);
                    break;
                }
                _ => break,
            }
        }
        let guarded = fetch.ancestors().filter(|a| matches!(a.kind(), CONDITIONAL_EXPR | IF_STMT)).any(|a| {
            a.first_child().is_some_and(|c| String::from_utf8_lossy(c.text()).contains("property_exists"))
        });
        if written || guarded {
            assigned.push((class.node, name));
        } else {
            reads.push((fetch, class.node, name));
        }
    }
    let found: Vec<_> =
        reads.into_iter().filter(|(_, c, n)| !assigned.iter().any(|(a, m)| a == c && m == n)).collect();
    for (fetch, _, name) in found {
        cx.report(fetch, format!("the class never declares or assigns a property `{name}`")).emit();
    }
}

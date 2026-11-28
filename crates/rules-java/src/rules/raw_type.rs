use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    CAST_EXPR, CLASS_LITERAL, CLASS_TYPE, EXTENDS_CLAUSE, IMPLEMENTS_CLAUSE, INSTANCEOF_EXPR, METHOD_REF,
    NAME_TOKENS, NEW_EXPR, TYPE_ARGS,
};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;

/// `List names = new ArrayList<>()` uses the raw type `List`: the compiler then checks
/// nothing about what goes in or comes out, and every read needs a cast that can fail at
/// run time.
///
/// Reported are the generic collection types of `java.util` and a few other generic JDK
/// types written without type arguments in declarations. Class literals, `instanceof`,
/// casts and method references are left alone, since raw types are what they take or
/// common there.
pub(crate) struct RawType(RuleInfo);

impl RawType {
    pub(crate) fn new() -> Self {
        Self(info(
            "generic-without-arguments",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a generic JDK type is used without type arguments",
        ))
    }
}

impl Default for RawType {
    fn default() -> Self {
        Self::new()
    }
}

const GENERIC: [&str; 22] = [
    "java.util.List",
    "java.util.ArrayList",
    "java.util.LinkedList",
    "java.util.Map",
    "java.util.HashMap",
    "java.util.LinkedHashMap",
    "java.util.TreeMap",
    "java.util.Set",
    "java.util.HashSet",
    "java.util.LinkedHashSet",
    "java.util.TreeSet",
    "java.util.Collection",
    "java.util.Iterator",
    "java.util.Optional",
    "java.util.Deque",
    "java.util.ArrayDeque",
    "java.util.Queue",
    "java.util.Comparator",
    "java.lang.Iterable",
    "java.lang.Comparable",
    "java.lang.ThreadLocal",
    "java.util.concurrent.Future",
];

impl Rule for RawType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_TYPE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for ty in cx.nodes_of(CLASS_TYPE) {
            let mut names = ty.child_tokens().filter(|t| NAME_TOKENS.contains(t.kind()));
            let (Some(name), None) = (names.next(), names.next()) else { continue };
            let simple = name.text();
            let Some(qualified) = GENERIC.iter().find(|q| {
                let q = q.as_bytes();
                q.len() > simple.len() && q.ends_with(simple) && q[q.len() - simple.len() - 1] == b'.'
            }) else {
                continue;
            };
            if ty.child(TYPE_ARGS).is_some() {
                continue;
            }
            let context = ty.parent().map(tx0_syntax::SyntaxNode::kind);
            let skip = matches!(context, Some(k) if [CLASS_LITERAL, INSTANCEOF_EXPR, CAST_EXPR, METHOD_REF, EXTENDS_CLAUSE, IMPLEMENTS_CLAUSE].contains(&k))
                || (context == Some(NEW_EXPR) && ty.parent().is_some_and(|n| n.child(TYPE_ARGS).is_some()));
            if skip || !scopes.type_is(name.text(), qualified) {
                continue;
            }
            found.push((ty, String::from_utf8_lossy(name.text()).into_owned()));
        }
        for (ty, name) in found {
            cx.report(ty, format!("`{name}` is used without type arguments")).emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_TYPE, TYPE_ARGS};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::decl::names_type;
use crate::scope::Scopes;
use crate::syntax::{calls_named, one_line};
use crate::types::{Type, class_type_of, declared_type, type_of};

/// `ids.contains(id)` with a `List<Long>` and an `int` id is always false: the `int` is
/// boxed to an `Integer`, and an `Integer` never equals a `Long`. `contains`, `remove`,
/// `indexOf`, `get` and `containsKey` take any `Object`, so the compiler lets a value of the
/// wrong type through, and the lookup silently finds nothing.
///
/// Reported when the collection's declared type arguments and the argument's type are both
/// strings, boxes or primitives, and they differ after boxing.
pub(crate) struct MismatchedLookupType(RuleInfo);

impl MismatchedLookupType {
    pub(crate) fn new() -> Self {
        Self(info(
            "mismatched-lookup-type",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a collection is searched for a value of a type its elements or keys can never have",
        ))
    }
}

impl Default for MismatchedLookupType {
    fn default() -> Self {
        Self::new()
    }
}

const COLLECTIONS: [&str; 12] = [
    "java.util.Collection",
    "java.util.List",
    "java.util.ArrayList",
    "java.util.LinkedList",
    "java.util.Set",
    "java.util.HashSet",
    "java.util.LinkedHashSet",
    "java.util.TreeSet",
    "java.util.Queue",
    "java.util.Deque",
    "java.util.ArrayDeque",
    "java.util.SortedSet",
];

const MAPS: [&str; 6] = [
    "java.util.Map",
    "java.util.HashMap",
    "java.util.LinkedHashMap",
    "java.util.TreeMap",
    "java.util.SortedMap",
    "java.util.concurrent.ConcurrentHashMap",
];

impl Rule for MismatchedLookupType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let methods = ["contains", "remove", "indexOf", "lastIndexOf", "get", "containsKey", "containsValue"];
        for (expr, call) in calls_named(cx, &methods) {
            let (Some(receiver), Some(arg)) = (call.receiver, call.arguments().next()) else { continue };
            if call.arg_count() != 1 {
                continue;
            }
            let Some(ty) = class_type_of(&scopes, receiver) else { continue };
            let Some(args) = ty.child(TYPE_ARGS) else { continue };
            let params: Vec<SyntaxNode<'_>> = args.children().filter(|c| c.kind() == CLASS_TYPE).collect();
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            let expected = if COLLECTIONS.iter().any(|q| names_type(&scopes, ty, q)) && params.len() == 1 {
                // `remove(int)` and `get(int)` of a list take an index.
                if matches!(name.as_str(), "contains" | "remove" | "indexOf" | "lastIndexOf") {
                    params[0]
                } else {
                    continue;
                }
            } else if MAPS.iter().any(|q| names_type(&scopes, ty, q)) && params.len() == 2 {
                match name.as_str() {
                    "get" | "containsKey" | "remove" => params[0],
                    "containsValue" => params[1],
                    _ => continue,
                }
            } else {
                continue;
            };
            let Some(element) = declared_type(&scopes, expected).filter(|t| simple(*t)) else { continue };
            let Some(given) = type_of(&scopes, arg).map(boxed).filter(|t| simple(*t)) else { continue };
            if name == "remove"
                && given == Type::Class("java.lang.Integer")
                && COLLECTIONS.iter().any(|q| names_type(&scopes, ty, q))
                && type_of(&scopes, arg) == Some(Type::Int)
            {
                continue;
            }
            if element == given {
                continue;
            }
            let shown = one_line(cx, arg);
            let element_name = cx.text_of(expected).to_owned();
            cx.report(expr, format!("`{shown}` can never equal an element of type `{element_name}`"))
                .note("the lookup takes any object and silently finds nothing for the wrong type")
                .emit();
        }
    }
}

/// Whether a type is a string or a box, the types whose `equals` rejects every other type.
fn simple(ty: Type) -> bool {
    ty.is_boxed() || ty == crate::types::STRING
}

/// The box a primitive value becomes when passed as an `Object`.
fn boxed(ty: Type) -> Type {
    match ty {
        Type::Boolean => Type::Class("java.lang.Boolean"),
        Type::Byte => Type::Class("java.lang.Byte"),
        Type::Short => Type::Class("java.lang.Short"),
        Type::Char => Type::Class("java.lang.Character"),
        Type::Int => Type::Class("java.lang.Integer"),
        Type::Long => Type::Class("java.lang.Long"),
        Type::Float => Type::Class("java.lang.Float"),
        Type::Double => Type::Class("java.lang.Double"),
        other => other,
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARRAY_TYPE, DIMS, DOT3, L_BRACK, PRIMITIVE_TYPE};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::{calls_named, one_line};
use crate::types::names_class;

/// `Arrays.asList(counts)` with an `int[]` makes a list with one element, the array
/// itself: the varargs parameter takes objects, and a primitive array is one object.
/// `Arrays.stream(counts).boxed()` or a loop gives the elements. `List.of` and `Stream.of`
/// are left alone, since lists of arrays are often made with them on purpose.
///
/// Reported when the only argument is a variable declared as an array of a primitive type.
pub(crate) struct PrimitiveArrayAsList(RuleInfo);

impl PrimitiveArrayAsList {
    pub(crate) fn new() -> Self {
        Self(info(
            "primitive-array-as-list",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an array of primitives passed to `Arrays.asList` becomes the single element of the list",
        ))
    }
}

impl Default for PrimitiveArrayAsList {
    fn default() -> Self {
        Self::new()
    }
}

const FACTORIES: [(&str, &str); 1] = [("java.util.Arrays", "asList")];

impl Rule for PrimitiveArrayAsList {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["asList"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for (expr, call) in calls_named(cx, &["asList"]) {
            let Some(receiver) = call.receiver else { continue };
            let Some((class, method)) =
                FACTORIES.iter().find(|(c, m)| call.named(m) && names_class(&scopes, receiver, c))
            else {
                continue;
            };
            let mut args = call.arguments();
            let (Some(arg), None) = (args.next(), args.next()) else { continue };
            let Some(var) = scopes.variable_of(arg) else { continue };
            let Some(ty) = var.ty else { continue };
            let element = if ty.kind() == ARRAY_TYPE { ty.first_child() } else { Some(ty) };
            let brackets = |n: SyntaxNode<'_>| {
                n.children()
                    .filter(|c| c.kind() == DIMS)
                    .flat_map(SyntaxNode::child_tokens)
                    .filter(|t| t.kind() == L_BRACK)
                    .count()
            };
            let dims = brackets(ty)
                + brackets(var.node)
                + usize::from(var.node.child_tokens().any(|t| t.kind() == DOT3));
            let primitive_array = element.is_some_and(|e| e.kind() == PRIMITIVE_TYPE) && dims == 1;
            if !primitive_array {
                continue;
            }
            let simple = class.rsplit('.').next().unwrap_or(class);
            let text = one_line(cx, arg);
            cx.report(expr, format!("`{simple}.{method}({text})` holds the array as its only element"))
                .note("a primitive array is a single object to a varargs parameter")
                .emit();
        }
    }
}

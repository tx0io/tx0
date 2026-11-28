use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_BODY, CLASS_TYPE, INITIALIZER, NEW_EXPR, STATIC_KW};

use crate::decl;

/// `new HashMap<>() {{ put("a", 1); }}` creates an anonymous subclass of `HashMap` only to
/// run an initializer. Each use is a new class; inside an instance method it holds a
/// hidden reference to the outer object, which keeps it alive and drags it into
/// serialization; and `equals` of some collections then fails on the class check.
/// `Map.of` or plain calls after creation do the same without a subclass.
///
/// Reported is an anonymous class of a collection or map whose body holds nothing but
/// instance initializers.
pub(crate) struct DoubleBraceInitialization(RuleInfo);

impl DoubleBraceInitialization {
    pub(crate) fn new() -> Self {
        Self(info(
            "anonymous-collection-subclass",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a collection is filled in an anonymous subclass with an initializer block",
        ))
    }
}

impl Default for DoubleBraceInitialization {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DoubleBraceInitialization {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NEW_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for new in cx.nodes_of(NEW_EXPR) {
            let Some(body) = new.child(CLASS_BODY) else { continue };
            let Some(name) = new.child(CLASS_TYPE).and_then(decl::simple_name) else { continue };
            let collection = [&b"Map"[..], b"List", b"Set", b"Queue", b"Deque", b"Collection"]
                .iter()
                .any(|s| name.ends_with(s));
            let members: Vec<_> = body.children().collect();
            if collection
                && !members.is_empty()
                && members.iter().all(|m| m.kind() == INITIALIZER && m.child_token(STATIC_KW).is_none())
            {
                found.push((
                    new.child(CLASS_TYPE).unwrap_or(new),
                    "this creates an anonymous subclass of the collection only to fill it",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_BODY, CLASS_DECL, METHOD_DECL, NAME, PRIVATE_KW};

use crate::decl;

/// A private method used only by one nested class belongs to that class. Kept in the outer
/// class, it suggests a use there that does not exist.
///
/// Reported is a private method of a class, other than one called by name through
/// reflection or serialization, all of whose calls in the file are inside one and the same
/// nested class.
pub(crate) struct PrivateMethodForInnerClass(RuleInfo);

impl PrivateMethodForInnerClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "private-method-for-inner-class",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "every caller of a private method sits inside one and the same nested class",
        ))
    }
}

impl Default for PrivateMethodForInnerClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PrivateMethodForInnerClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        let calls = super::support::calls_named;
        for class in cx.nodes_of(CLASS_DECL) {
            for method in
                decl::members(class).filter(|m| m.kind() == METHOD_DECL && decl::has_modifier(*m, PRIVATE_KW))
            {
                let Some(name) = decl::name(method) else { continue };
                if matches!(
                    name,
                    b"writeObject" | b"readObject" | b"readObjectNoData" | b"readResolve" | b"writeReplace"
                ) {
                    continue;
                }
                let name_text = String::from_utf8_lossy(name).into_owned();
                let mut holder = None;
                let mut all_inner = true;
                let mut count = 0;
                for (node, call) in calls(cx, &[name_text.as_str()]) {
                    if call.receiver.is_some_and(|r| r.kind() != tx0_java::kind::THIS_EXPR)
                        || !class.text_range().contains(node.text_range().start)
                    {
                        continue;
                    }
                    count += 1;
                    let inner = node
                        .ancestors()
                        .take_while(|a| *a != class)
                        .filter(|a| a.kind() == CLASS_BODY && a.parent() != Some(class))
                        .last()
                        .and_then(tx0_syntax::SyntaxNode::parent);
                    match inner {
                        Some(i) if i.kind() == CLASS_DECL && holder.is_none_or(|h| h == i) => {
                            holder = Some(i);
                        }
                        _ => all_inner = false,
                    }
                }
                if count > 0 && all_inner && holder.is_some() {
                    found.push(method);
                }
            }
        }
        for method in found {
            cx.report(method.child(NAME).unwrap_or(method), "only one nested class calls this method").emit();
        }
    }
}

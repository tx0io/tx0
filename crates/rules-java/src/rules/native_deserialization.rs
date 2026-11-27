use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_TYPE, NEW_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::decl::names_type;
use crate::scope::Scopes;

/// `new ObjectInputStream(input).readObject()` recreates whatever object graph the bytes
/// describe, running code of the classes involved while it does. Bytes from outside the
/// program can name classes on the class path whose deserialization does harm, a well-known
/// route to remote code execution (CWE-502). A data format such as JSON with explicit
/// types, or an `ObjectInputFilter`, keeps that under control.
///
/// Reported is every `ObjectInputStream` created; whether its input is trusted cannot be
/// seen from the code, so the rule is in the strict tier.
pub(crate) struct NativeDeserialization(RuleInfo);

impl NativeDeserialization {
    pub(crate) fn new() -> Self {
        Self(info(
            "native-deserialization",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-502"],
            "objects are read back with Java's built-in serialization",
        ))
    }
}

impl Default for NativeDeserialization {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NativeDeserialization {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for new in cx.nodes_of(NEW_EXPR) {
            let stream =
                new.child(CLASS_TYPE).is_some_and(|t| names_type(&scopes, t, "java.io.ObjectInputStream"));
            if !stream || new.child(tx0_java::kind::CLASS_BODY).is_some() {
                continue;
            }
            cx.report(new, "this stream recreates any object graph its input describes")
                .note("read untrusted input with a data format, or set an `ObjectInputFilter`")
                .emit();
        }
    }
}

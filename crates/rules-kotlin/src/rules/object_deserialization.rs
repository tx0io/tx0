use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `ObjectInputStream(input).readObject()` creates whatever classes the stream names and runs
/// their deserialization code, so a crafted stream from an untrusted source can run code in the
/// program. A data format such as JSON with a fixed schema, or an object input filter, limits
/// what is read.
pub(crate) struct ObjectDeserialization(RuleInfo);

impl ObjectDeserialization {
    pub(crate) fn new() -> Self {
        Self(info(
            "java-deserialization",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-502"],
            "objects are read with Java serialization, which runs code chosen by the data",
        ))
    }
}

impl Default for ObjectDeserialization {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ObjectDeserialization {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.callee.kind() != NAME_REF
                || call.name() != Some("ObjectInputStream")
                || call.arg_count() != 1
            {
                continue;
            }
            cx.report(node, "Java serialization creates whatever classes the data names")
                .note("read a data format with a fixed schema, or set an object input filter")
                .emit();
        }
    }
}

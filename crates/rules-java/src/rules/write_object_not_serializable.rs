use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::java::JType;

use crate::summary::uses;
use crate::typed::{is_a, never_serializable};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// `ObjectOutputStream.writeObject` throws `NotSerializableException` for an object whose class
/// does not implement `Serializable`. The argument is typed across files; reported when its
/// class is a concrete class that is not `Serializable` and is final, or a class of the project
/// of which no subclass in the project is `Serializable`.
pub(crate) struct WriteObjectNotSerializable(RuleInfo);

impl WriteObjectNotSerializable {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "write-object-of-non-serializable-type",
                Tier::Default,
                Level::Error,
                &["bug"],
                "`writeObject` is given an object whose class can never be serialized",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for WriteObjectNotSerializable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WriteObjectNotSerializable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for WriteObjectNotSerializable {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        let mut j = cx.java();
        for u in summary.uses.iter().filter(|u| u.kind == uses::WRITE_OBJECT) {
            let [recv, arg] = summary.use_args(u) else { continue };
            let receiver = j.expr(*recv);
            let Some(stream) = receiver.class().cloned() else { continue };
            if is_a(&mut j, &stream, "java.io.ObjectOutput") != Some(true) {
                continue;
            }
            let JType::Class(class, _) = j.expr(*arg) else { continue };
            if !never_serializable(&mut j, &class) {
                continue;
            }
            let shown = j.simple_name(&class);
            j.cx()
                .report(
                    u.anchor,
                    format!("`{shown}` does not implement `Serializable`, so `writeObject` throws"),
                )
                .note("`writeObject` throws `NotSerializableException` for such objects")
                .emit();
        }
    }
}

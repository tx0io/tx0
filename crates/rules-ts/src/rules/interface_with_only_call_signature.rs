use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_SIGNATURE, EXTENDS_CLAUSE, INTERFACE_DECL, NAME, OBJECT_TYPE};

use super::info;

/// An interface with a single call signature and nothing else describes a function. A
/// function type alias, `type Handler = (event: Event) => void`, says so in one line.
///
/// Reported are interfaces without `extends` whose only member is a call signature.
pub(crate) struct InterfaceWithOnlyCallSignature(RuleInfo);

impl InterfaceWithOnlyCallSignature {
    pub(crate) fn new() -> Self {
        Self(info(
            "interface-with-only-call-signature",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an interface declares only a call signature, which a function type says directly",
        ))
    }
}

impl Default for InterfaceWithOnlyCallSignature {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InterfaceWithOnlyCallSignature {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(INTERFACE_DECL) {
            if decl.child(EXTENDS_CLAUSE).is_some() {
                continue;
            }
            let Some(body) = decl.child(OBJECT_TYPE) else { continue };
            let members: Vec<_> = body.children().collect();
            if let [only] = members.as_slice()
                && only.kind() == CALL_SIGNATURE
            {
                cx.report(
                    decl.child(NAME).unwrap_or(decl),
                    "this interface only describes a function, which a function type says directly",
                )
                .emit();
            }
        }
    }
}

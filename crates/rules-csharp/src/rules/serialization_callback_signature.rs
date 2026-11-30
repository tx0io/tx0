use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{METHOD_DECL, NAME, PARAM, PARAM_LIST, TYPE_PARAMS};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{attributes, name_text, uses_namespace};
use crate::types::{type_child, type_text};

/// A method marked `[OnSerializing]`, `[OnSerialized]`, `[OnDeserializing]` or
/// `[OnDeserialized]` is called by the serializer with one `StreamingContext`; with another
/// signature serialization fails at run time with an exception, in the data contract
/// serializer and in Json.NET alike. The method must return `void`, take exactly one
/// `StreamingContext` parameter and have no type parameters. Files that import protobuf-net,
/// which also calls such methods without a context, are left alone.
pub(crate) struct SerializationCallbackSignature(RuleInfo);

impl SerializationCallbackSignature {
    pub(crate) fn new() -> Self {
        Self(info(
            "serialization-callback-signature",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a serialization callback does not have the signature the serializer calls, so serializing fails at run time",
        ))
    }
}

impl Default for SerializationCallbackSignature {
    fn default() -> Self {
        Self::new()
    }
}

const CALLBACKS: &[&str] = &["OnSerializing", "OnSerialized", "OnDeserializing", "OnDeserialized"];

impl Rule for SerializationCallbackSignature {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        // protobuf-net calls these methods with or without a context.
        if uses_namespace(cx, "ProtoBuf") {
            return;
        }
        for decl in cx.nodes_of(METHOD_DECL) {
            let attrs = attributes(decl);
            let Some(callback) = attrs.iter().find(|a| CALLBACKS.contains(&a.as_str())) else { continue };
            let params: Vec<SyntaxNode<'_>> = decl
                .child(PARAM_LIST)
                .into_iter()
                .flat_map(SyntaxNode::children)
                .filter(|p| p.kind() == PARAM)
                .collect();
            let returns = type_child(decl).map(type_text).unwrap_or_default();
            let problem = if returns != "void" {
                format!("returns `{returns}`")
            } else if decl.child(TYPE_PARAMS).is_some() {
                "has type parameters".to_owned()
            } else if params.len() != 1 {
                format!("takes {} parameters", params.len())
            } else {
                let ty = type_child(params[0]).map(type_text).unwrap_or_default();
                if ty.rsplit('.').next() == Some("StreamingContext") {
                    continue;
                }
                format!("takes a `{ty}`")
            };
            let method = name_text(decl);
            cx.report(
                decl.child(NAME).unwrap_or(decl),
                format!("`[{callback}]` method `{method}` {problem}"),
            )
            .note("the serializer calls it as `void M(StreamingContext context)` and throws otherwise")
            .emit();
        }
    }
}

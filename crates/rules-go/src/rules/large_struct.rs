use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_go::kind::{FIELD_DECL, IDENT, STRUCT_TYPE, TYPE_SPEC};
use tx0_rule::{Context, Rule};

use super::info;

/// A struct with very many fields usually holds several things that change for different
/// reasons, and every function that receives it can touch all of them. Grouping related
/// fields into types of their own keeps each part small.
///
/// Reported are struct types declared with more fields than the parameter `max_fields`,
/// 30 by default. Embedded fields count once each.
pub(crate) struct LargeStruct(RuleInfo);

impl LargeStruct {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "large-struct",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a struct declares more fields than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_fields".to_owned(),
            default: ParamValue::Integer(30),
            description: "the most fields a struct may declare".to_owned(),
        }];
        Self(info)
    }
}

impl Default for LargeStruct {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LargeStruct {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_fields")).unwrap_or(usize::MAX);
        for spec in cx.nodes_of(TYPE_SPEC) {
            let Some(body) = spec.children().find(|c| c.kind() == STRUCT_TYPE) else { continue };
            let fields: usize = body
                .children()
                .filter(|c| c.kind() == FIELD_DECL)
                .map(|f| f.child_tokens().filter(|t| t.kind() == IDENT).count().max(1))
                .sum();
            if fields <= max {
                continue;
            }
            let Some(name) = spec.child_token(IDENT) else { continue };
            let range = name.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(spec),
                format!(
                    "`{}` declares {fields} fields, more than {max}",
                    String::from_utf8_lossy(name.text())
                ),
            )
            .emit();
        }
    }
}

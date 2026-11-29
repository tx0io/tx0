//! A media feature that CSS does not define, such as `(max-widht: 600px)`. The query
//! never matches.

use tx0_css::kind::{AT_RULE, COLON, IDENT, PARENS, PRELUDE};
use tx0_rule::Context;

use crate::data::{MEDIA_FEATURES, listed, unprefixed};
use crate::syntax::at_rule_name;

declare!(
    UnknownMediaFeature,
    "unknown-media-feature",
    Recommended,
    ["bug"],
    "a media query tests a feature that does not exist"
);

fn check(cx: &mut Context<'_>) {
    let rules: Vec<_> = cx.nodes_of(AT_RULE).filter(|r| at_rule_name(*r) == "media").collect();
    for rule in rules {
        let Some(prelude) = rule.child(PRELUDE) else { continue };
        for parens in prelude.descendants().filter(|n| n.kind() == PARENS) {
            let mut tokens = parens.child_tokens();
            let (Some(_open), Some(name), Some(colon)) = (tokens.next(), tokens.next(), tokens.next()) else {
                continue;
            };
            if name.kind() != IDENT || colon.kind() != COLON {
                continue;
            }
            let feature = String::from_utf8_lossy(name.text()).to_ascii_lowercase();
            let bare =
                feature.strip_prefix("min-").or_else(|| feature.strip_prefix("max-")).unwrap_or(&feature);
            if listed(MEDIA_FEATURES, bare) || unprefixed(&feature).1 || feature.starts_with("--") {
                continue;
            }
            let range = name.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(rule),
                format!("`{feature}` is not a media feature"),
            )
            .emit();
        }
    }
}

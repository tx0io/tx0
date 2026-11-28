//! A reference to `${pom.version}`, `${version}` or another property of the `pom.` or
//! bare form. Maven deprecated them in favor of `${project.version}` and friends, and warns
//! on every build.

use tx0_rule::Context;
use tx0_xml::kind::TEXT;

use super::is_pom;

declare!(
    MavenLegacyProperty,
    "maven-legacy-property",
    Recommended,
    ["maintainability"],
    "a Maven expression uses a deprecated property prefix"
);

const BARE: &[&str] = &["version", "artifactId", "groupId", "name", "description", "packaging", "basedir"];

fn check(cx: &mut Context<'_>) {
    if !is_pom(cx) {
        return;
    }
    let mut found = Vec::new();
    for (i, token) in cx.tree().tokens().iter().enumerate() {
        if token.kind != TEXT {
            continue;
        }
        let token = cx.tree().token(tx0_syntax::TokenId(u32::try_from(i).unwrap_or(0)));
        let text = String::from_utf8_lossy(token.text()).into_owned();
        for (at, _) in text.match_indices("${") {
            let Some(end) = text[at..].find('}') else { continue };
            let name = &text[at + 2..at + end];
            if name.starts_with("pom.") || BARE.contains(&name) && name != "basedir" {
                let start = token.text_range().start + u32::try_from(at).unwrap_or(0);
                found.push((start, u32::try_from(end + 1).unwrap_or(0), name.to_owned()));
            }
        }
    }
    for (start, len, name) in found {
        let modern = format!("project.{}", name.trim_start_matches("pom."));
        cx.report_span(
            tx0_diagnostics::Span::new(start, start + len),
            String::new(),
            format!("`${{{name}}}` is deprecated; write `${{{modern}}}`"),
        )
        .emit();
    }
}

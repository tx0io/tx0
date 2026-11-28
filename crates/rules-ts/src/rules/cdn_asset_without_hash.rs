use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// A script loaded from a CDN runs with the full rights of the page. If the CDN is
/// compromised or the file changes, the page runs whatever it serves. An `integrity`
/// attribute with the file's hash makes the browser refuse anything else.
///
/// Reported are JSX `<script>` elements whose `src` is an absolute `http`, `https` or
/// protocol-relative URL, without `integrity`, unless they spread attributes.
pub(crate) struct CdnAssetWithoutHash(RuleInfo);

impl CdnAssetWithoutHash {
    pub(crate) fn new() -> Self {
        Self(info(
            "cdn-asset-without-hash",
            Tier::Recommended,
            Level::Warning,
            &["security"],
            "a script or stylesheet is loaded from another site without an `integrity` hash",
        ))
    }
}

impl Default for CdnAssetWithoutHash {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CdnAssetWithoutHash {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            let url = match tag.name.as_str() {
                "script" => tag.text("src"),
                _ => None,
            };
            let Some(url) = url else { continue };
            let remote = url.starts_with("https://") || url.starts_with("http://") || url.starts_with("//");
            if remote && !tag.spread && !tag.has("integrity") {
                cx.report(tag.opening, "this loads code from another site without an `integrity` hash")
                    .emit();
            }
        }
    }
}

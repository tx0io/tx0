use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::PROPERTY;

use super::next_image_any_host::{images_objects, next_config};
use super::{calls, info};
use crate::syntax::{Constant, constant};

/// `images: { dangerouslyAllowSVG: true }` lets the Next.js image optimizer serve SVG files
/// from the site's own origin. An SVG can hold scripts, so one opened directly runs them
/// with the site's cookies and storage (CWE-79). A `contentSecurityPolicy` for the served
/// images, such as `"default-src 'self'; script-src 'none'; sandbox;"`, stops the scripts.
///
/// Reported is `dangerouslyAllowSVG: true` in an `images` object without a
/// `contentSecurityPolicy` or a spread that may set one, in a file named `next.config` with any script extension.
pub(crate) struct NextImageSvgWithoutCsp(RuleInfo);

impl NextImageSvgWithoutCsp {
    pub(crate) fn new() -> Self {
        Self(info(
            "next-image-svg-without-csp",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-79"],
            "the Next.js image optimizer serves SVG files without a content security policy",
        ))
    }
}

impl Default for NextImageSvgWithoutCsp {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NextImageSvgWithoutCsp {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[PROPERTY]).text(&["dangerouslyAllowSVG"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !next_config(cx.path()) {
            return;
        }
        let mut found = Vec::new();
        for images in images_objects(cx) {
            let Some(allow) = calls::property(images, "dangerouslyAllowSVG") else { continue };
            let spread = images.children().any(|m| m.kind() == tx0_ts::kind::SPREAD_ELEMENT);
            if !spread
                && constant(allow) == Some(Constant::Bool(true))
                && calls::property(images, "contentSecurityPolicy").is_none()
            {
                found.push(allow);
            }
        }
        for node in found {
            cx.report(node, "SVG files are served from the site's origin without a policy that stops their scripts")
                .note("add `contentSecurityPolicy: \"default-src 'self'; script-src 'none'; sandbox;\"` to `images`")
                .emit();
        }
    }
}

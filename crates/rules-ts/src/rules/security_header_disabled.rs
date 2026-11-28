use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{OBJECT_EXPR, PROPERTY};

use super::{calls, info};
use crate::syntax::{Constant, constant, unparen};

/// The helmet middleware sets the response headers that make browsers enforce a content
/// security policy, refuse framing by other sites, keep to HTTPS and not guess content
/// types. Turning one of them off removes that protection for every response.
///
/// Reported are the options `contentSecurityPolicy`, `frameguard`, `xFrameOptions`,
/// `hsts`, `strictTransportSecurity`, `noSniff` and `xContentTypeOptions` set to `false`
/// in a call of `helmet`.
pub(crate) struct SecurityHeaderDisabled(RuleInfo);

impl SecurityHeaderDisabled {
    pub(crate) fn new() -> Self {
        Self(info(
            "security-header-disabled",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-693"],
            "a protective response header of helmet is turned off",
        ))
    }
}

impl Default for SecurityHeaderDisabled {
    fn default() -> Self {
        Self::new()
    }
}

const HEADERS: [&[u8]; 7] = [
    b"contentSecurityPolicy",
    b"frameguard",
    b"xFrameOptions",
    b"hsts",
    b"strictTransportSecurity",
    b"noSniff",
    b"xContentTypeOptions",
];

impl Rule for SecurityHeaderDisabled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR]).tokens(&["helmet"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls::named(cx, &["helmet"]) {
            let Some(options) =
                calls::args(call).first().map(|o| unparen(*o)).filter(|o| o.kind() == OBJECT_EXPR)
            else {
                continue;
            };
            for property in options.children().filter(|p| p.kind() == PROPERTY) {
                let Some(name) = calls::property_name(property) else { continue };
                let Some(value) = property.children().last() else { continue };
                if HEADERS.contains(&name.as_slice()) && constant(value) == Some(Constant::Bool(false)) {
                    let message = format!(
                        "turning off `{}` removes a protection from every response",
                        String::from_utf8_lossy(&name)
                    );
                    cx.report(property, message).emit();
                }
            }
        }
    }
}

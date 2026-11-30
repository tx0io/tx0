use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::ANNOTATION;
use tx0_rule::{Context, Rule, Triggers};

use super::facts::{annotation_simple_name, annotation_value};
use super::info;
use super::support::string_value;

/// Spring's `@Value` resolves a property only inside `${...}` and evaluates an expression
/// only inside `#{...}`; any other text is injected as it is. `@Value("app.timeout")`
/// therefore injects the string `app.timeout`, not the configured value, and a numeric or
/// duration field fails to convert it when the context starts.
///
/// Reported is a `@Value` whose value is a dotted name such as `server.port` or
/// `app.mail-sender`, without `${` or `#{`, in a file that imports Spring. Values that look
/// like host names, ending in a top-level domain, or like file names, which `@Value` loads as
/// resources, are left alone.
pub(crate) struct ValueWithoutPlaceholder(RuleInfo);

impl ValueWithoutPlaceholder {
    pub(crate) fn new() -> Self {
        Self(info(
            "value-without-placeholder",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a Spring `@Value` holds a property name without `${...}`, so the name itself is injected rather than the property",
        ))
    }
}

impl Default for ValueWithoutPlaceholder {
    fn default() -> Self {
        Self::new()
    }
}

/// Last parts of host names, which are values rather than property names.
const DOMAINS: [&str; 16] = [
    "com", "org", "net", "io", "de", "edu", "gov", "dev", "app", "info", "local", "cn", "uk", "eu", "biz",
    "cloud",
];

/// Extensions of files, which `@Value` loads as resources by their path.
const EXTENSIONS: [&str; 18] = [
    "sql",
    "json",
    "xml",
    "txt",
    "yml",
    "yaml",
    "properties",
    "csv",
    "html",
    "htm",
    "png",
    "jpg",
    "jpeg",
    "gif",
    "svg",
    "pem",
    "jks",
    "conf",
];

impl Rule for ValueWithoutPlaceholder {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ANNOTATION]).tokens(&["Value"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::support::imports_from(cx, "org.springframework") {
            return;
        }
        let mut found = Vec::new();
        for annotation in cx.nodes_of(ANNOTATION) {
            if annotation_simple_name(annotation) != Some(b"Value") {
                continue;
            }
            let Some(value) = annotation_value(annotation, "value") else { continue };
            let Some(text) = string_value(value) else { continue };
            if property_name(&text) {
                found.push((value, text));
            }
        }
        for (value, text) in found {
            cx.report(
                value,
                format!("this injects the text `{text}` itself; a property is read with `${{{text}}}`"),
            )
            .emit();
        }
    }
}

/// Whether a text looks like a property name: two or more dotted parts that each start
/// with a lowercase letter and hold letters, digits, `-` and `_`.
fn property_name(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() >= 2
        && parts.iter().all(|p| {
            p.bytes().next().is_some_and(|b| b.is_ascii_lowercase())
                && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
        && parts
            .last()
            .is_some_and(|last| last.len() > 2 && !DOMAINS.contains(last) && !EXTENSIONS.contains(last))
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{FIELD_DECL, METHOD_DECL, STATIC_KW};

use super::facts::{annotation_simple_name, annotations_named};
use crate::decl;

/// Dependency injection and bean validation work on instances: Spring and Jakarta
/// injection do not fill a `static` field marked `@Autowired`, `@Inject`, `@Value` or
/// `@Resource`, so it stays `null`, and Bean Validation ignores constraints such as
/// `@NotNull` on static fields, as the specification says.
///
/// Reported is one of these annotations on a static field, and `@Autowired` or `@Inject` on
/// a static method. Constraints count only in files that import Bean Validation, and
/// injection annotations not in files that use Guice, which can inject static members.
pub(crate) struct StaticMemberAnnotation(RuleInfo);

impl StaticMemberAnnotation {
    pub(crate) fn new() -> Self {
        Self(info(
            "static-member-annotation",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an injection or validation annotation sits on a static field, where it is ignored",
        ))
    }
}

impl Default for StaticMemberAnnotation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StaticMemberAnnotation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in [FIELD_DECL, METHOD_DECL] {
            for member in cx.nodes_of(kind) {
                if !decl::has_modifier(member, STATIC_KW) {
                    continue;
                }
                let names: &[&str] = if kind == FIELD_DECL { &FIELD } else { &["Autowired", "Inject"] };
                for annotation in annotations_named(member, names) {
                    let name =
                        annotation_simple_name(annotation).map(String::from_utf8_lossy).unwrap_or_default();
                    if !applies(cx.text(), &name) {
                        continue;
                    }
                    found.push((annotation, format!("`@{name}` is ignored on a static member")));
                }
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

/// Whether the annotation of this name belongs to a framework that ignores it on static
/// members: the constraints only when the file uses Bean Validation, since `@NotNull` of
/// nullness checkers is valid on a static field, and injection unless the file uses Guice,
/// which injects static members it is asked to with `requestStaticInjection`.
fn applies(text: &str, name: &str) -> bool {
    if matches!(name, "Autowired" | "Inject" | "Value" | "Resource") {
        !text.contains("com.google.inject")
    } else {
        text.contains("javax.validation") || text.contains("jakarta.validation")
    }
}

/// Annotations that injection or validation reads only on instance fields.
const FIELD: [&str; 19] = [
    "Autowired",
    "Inject",
    "Value",
    "Resource",
    "NotNull",
    "NotBlank",
    "NotEmpty",
    "Size",
    "Min",
    "Max",
    "Pattern",
    "Email",
    "Positive",
    "PositiveOrZero",
    "Negative",
    "Past",
    "Future",
    "DecimalMin",
    "DecimalMax",
];

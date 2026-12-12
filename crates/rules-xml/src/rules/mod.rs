//! The rules of the XML pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`]. The families: well-formedness and encodings of every XML file, and the
//! security and correctness of Maven, Android, Spring, Java web and .NET project files.

use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::doc::{Doc, El};

/// Declares the type of a rule whose check is the function `check` of its module.
macro_rules! declare {
    ($ty:ident, $name:literal, $tier:ident, [$($tag:literal),*], $summary:literal) => {
        declare!($ty, $name, $tier, [$($tag),*], $summary, []);
    };
    ($ty:ident, $name:literal, $tier:ident, [$($tag:literal),*], $summary:literal,
     [$(($param:literal, $default:expr, $description:literal)),*]) => {
        pub(crate) struct $ty(tx0_config::RuleInfo);

        impl $ty {
            pub(crate) fn new() -> Self {
                Self($crate::rules::info(
                    $name,
                    tx0_config::Tier::$tier,
                    &[$($tag),*],
                    $summary,
                    &[$(($param, $default, $description)),*],
                ))
            }
        }

        impl Default for $ty {
            fn default() -> Self {
                Self::new()
            }
        }

        impl tx0_rule::Rule for $ty {
            fn info(&self) -> &tx0_config::RuleInfo {
                &self.0
            }

            fn check(&self, cx: &mut tx0_rule::Context<'_>) {
                check(cx);
            }
        }
    };
}

// mods:begin
mod android_backup_allowed;
mod android_backup_unset;
mod android_cleartext_config;
mod android_cleartext_traffic;
mod android_debuggable;
mod android_exported_without_permission;
mod android_implicit_export;
mod android_normal_permission;
mod android_secret_in_manifest;
mod android_shared_user_id;
mod android_task_hijacking;
mod android_test_only;
mod cdata_end_in_text;
mod control_character;
mod declaration_not_first;
mod dotnet_absolute_hint_path;
mod dotnet_duplicate_package;
mod dotnet_end_of_life_framework;
mod dotnet_floating_version;
mod dotnet_unsafe_blocks;
mod double_dash_in_comment;
mod duplicate_attribute;
mod encoding_mismatch;
mod external_entity;
mod invalid_standalone;
mod less_than_in_value;
mod maven_dependency_without_version;
mod maven_duplicate_dependency;
mod maven_duplicate_plugin;
mod maven_dynamic_version;
mod maven_insecure_repository;
mod maven_legacy_property;
mod maven_missing_encoding;
mod maven_missing_model_version;
mod maven_plugin_without_version;
mod maven_skipped_tests;
mod maven_snapshot_in_release;
mod maven_system_scope;
mod nesting_depth;
mod password_in_config;
mod remote_dtd;
mod several_root_elements;
mod spring_csrf_disabled;
mod spring_duplicate_bean;
mod svg_event_handler;
mod svg_script;
mod text_outside_root;
mod todo_comment;
mod undeclared_prefix;
mod undefined_entity;
mod unescaped_ampersand;
mod unknown_encoding;
mod web_constraint_without_auth;
mod web_directory_listing;
mod web_insecure_session_cookie;
mod web_long_session;
mod web_method_constraint;
mod web_missing_error_page;
mod web_transport_not_confidential;
mod web_undefined_servlet;
mod xslt_unescaped_output;
// mods:end

/// Every rule of the packs.
#[must_use]
#[allow(clippy::too_many_lines, reason = "a list of the rules, which reads best in one piece")]
pub fn all() -> Vec<Box<dyn Rule>> {
    vec![
        // rules:begin
        Box::new(android_backup_allowed::AndroidBackupAllowed::new()),
        Box::new(android_backup_unset::AndroidBackupUnset::new()),
        Box::new(android_cleartext_config::AndroidCleartextConfig::new()),
        Box::new(android_cleartext_traffic::AndroidCleartextTraffic::new()),
        Box::new(android_debuggable::AndroidDebuggable::new()),
        Box::new(android_exported_without_permission::AndroidExportedWithoutPermission::new()),
        Box::new(android_implicit_export::AndroidImplicitExport::new()),
        Box::new(android_normal_permission::AndroidNormalPermission::new()),
        Box::new(android_secret_in_manifest::AndroidSecretInManifest::new()),
        Box::new(android_shared_user_id::AndroidSharedUserId::new()),
        Box::new(android_task_hijacking::AndroidTaskHijacking::new()),
        Box::new(android_test_only::AndroidTestOnly::new()),
        Box::new(cdata_end_in_text::CdataEndInText::new()),
        Box::new(control_character::ControlCharacter::new()),
        Box::new(declaration_not_first::DeclarationNotFirst::new()),
        Box::new(dotnet_absolute_hint_path::DotnetAbsoluteHintPath::new()),
        Box::new(dotnet_duplicate_package::DotnetDuplicatePackage::new()),
        Box::new(dotnet_end_of_life_framework::DotnetEndOfLifeFramework::new()),
        Box::new(dotnet_floating_version::DotnetFloatingVersion::new()),
        Box::new(dotnet_unsafe_blocks::DotnetUnsafeBlocks::new()),
        Box::new(double_dash_in_comment::DoubleDashInComment::new()),
        Box::new(duplicate_attribute::DuplicateAttribute::new()),
        Box::new(encoding_mismatch::EncodingMismatch::new()),
        Box::new(external_entity::ExternalEntity::new()),
        Box::new(invalid_standalone::InvalidStandalone::new()),
        Box::new(less_than_in_value::LessThanInValue::new()),
        Box::new(maven_dependency_without_version::MavenDependencyWithoutVersion::new()),
        Box::new(maven_duplicate_dependency::MavenDuplicateDependency::new()),
        Box::new(maven_duplicate_plugin::MavenDuplicatePlugin::new()),
        Box::new(maven_dynamic_version::MavenDynamicVersion::new()),
        Box::new(maven_insecure_repository::MavenInsecureRepository::new()),
        Box::new(maven_legacy_property::MavenLegacyProperty::new()),
        Box::new(maven_missing_encoding::MavenMissingEncoding::new()),
        Box::new(maven_missing_model_version::MavenMissingModelVersion::new()),
        Box::new(maven_plugin_without_version::MavenPluginWithoutVersion::new()),
        Box::new(maven_skipped_tests::MavenSkippedTests::new()),
        Box::new(maven_snapshot_in_release::MavenSnapshotInRelease::new()),
        Box::new(maven_system_scope::MavenSystemScope::new()),
        Box::new(nesting_depth::NestingDepth::new()),
        Box::new(password_in_config::PasswordInConfig::new()),
        Box::new(remote_dtd::RemoteDtd::new()),
        Box::new(several_root_elements::SeveralRootElements::new()),
        Box::new(spring_csrf_disabled::SpringCsrfDisabled::new()),
        Box::new(spring_duplicate_bean::SpringDuplicateBean::new()),
        Box::new(svg_event_handler::SvgEventHandler::new()),
        Box::new(svg_script::SvgScript::new()),
        Box::new(text_outside_root::TextOutsideRoot::new()),
        Box::new(todo_comment::TodoComment::new()),
        Box::new(undeclared_prefix::UndeclaredPrefix::new()),
        Box::new(undefined_entity::UndefinedEntity::new()),
        Box::new(unescaped_ampersand::UnescapedAmpersand::new()),
        Box::new(unknown_encoding::UnknownEncoding::new()),
        Box::new(web_constraint_without_auth::WebConstraintWithoutAuth::new()),
        Box::new(web_directory_listing::WebDirectoryListing::new()),
        Box::new(web_insecure_session_cookie::WebInsecureSessionCookie::new()),
        Box::new(web_long_session::WebLongSession::new()),
        Box::new(web_method_constraint::WebMethodConstraint::new()),
        Box::new(web_missing_error_page::WebMissingErrorPage::new()),
        Box::new(web_transport_not_confidential::WebTransportNotConfidential::new()),
        Box::new(web_undefined_servlet::WebUndefinedServlet::new()),
        Box::new(xslt_unescaped_output::XsltUnescapedOutput::new()), // rules:end
    ]
}

/// Metadata of a rule in the `tx0/xml` package, at version 1, with integer parameters
/// given as name, default and description.
fn info(name: &str, tier: Tier, tags: &[&str], summary: &str, params: &[(&str, i64, &str)]) -> RuleInfo {
    RuleInfo {
        id: format!("tx0/xml:{name}"),
        tier,
        level: Level::Warning,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        params: params
            .iter()
            .map(|(name, default, description)| Param {
                name: (*name).to_owned(),
                default: ParamValue::Integer(*default),
                description: (*description).to_owned(),
            })
            .collect(),
        summary: summary.to_owned(),
        version: 1,
        depth: tx0_config::Depth::Fast,
    }
}

/// Reports a finding at the start tag of an element.
fn at_tag(cx: &mut Context<'_>, doc: &Doc<'_>, element: &El, message: impl Into<String>) {
    cx.report(doc.tag(element), message).emit();
}

/// Reports a finding at an attribute of an element.
fn at_attr(cx: &mut Context<'_>, doc: &Doc<'_>, element: &El, name: &str, message: impl Into<String>) {
    match element.attr(name) {
        Some(attr) => cx.report(doc.attr_node(attr), message).emit(),
        None => at_tag(cx, doc, element, message),
    }
}

/// Whether a file is a template that makes XML rather than XML itself: it holds the tags
/// of Django, Jinja or Twig (`{% %}`), of Go templates, Hugo or Handlebars (`{{ }}`), or of
/// ERB, JSP or ASP (`<% %>`). The rules about well-formedness do not run on such a file,
/// since the text around the tags is not the document that is served.
pub(crate) fn templated(text: &[u8]) -> bool {
    let pair = |open: &[u8], close: &[u8]| {
        text.windows(open.len())
            .position(|w| w == open)
            .is_some_and(|at| text[at + open.len()..].windows(close.len()).any(|w| w == close))
    };
    pair(b"{%", b"%}") || pair(b"{{", b"}}") || pair(b"<%", b"%>")
}

/// The file name of the checked file.
fn file_name<'a>(cx: &Context<'a>) -> &'a str {
    cx.path().rsplit('/').next().unwrap_or(cx.path())
}

/// Whether the checked file is a Maven project: `pom.xml`, or a `project` root in the
/// Maven namespace.
fn is_pom(cx: &Context<'_>) -> bool {
    let name = file_name(cx);
    name == "pom.xml"
        || std::path::Path::new(name).extension().is_some_and(|e| e.eq_ignore_ascii_case("pom"))
        || cx.text_has("http://maven.apache.org/POM/4.0.0")
}

/// Whether the checked file is an Android manifest: by its name, or by a `manifest` root
/// that binds the Android namespace.
fn is_manifest(cx: &Context<'_>) -> bool {
    if file_name(cx) == "AndroidManifest.xml" {
        return true;
    }
    let doc = Doc::of(cx);
    doc.root().is_some_and(|r| r.local() == "manifest" && r.attr("xmlns:android").is_some())
}

/// Whether the checked file is an `MSBuild` project or props file.
fn is_msbuild(cx: &Context<'_>) -> bool {
    let name = file_name(cx);
    let by_name = ["csproj", "vbproj", "fsproj", "props", "targets"]
        .iter()
        .any(|e| std::path::Path::new(name).extension().is_some_and(|x| x.eq_ignore_ascii_case(e)));
    by_name
        || Doc::of(cx).root().is_some_and(|r| {
            r.name == "Project"
                && (r.attr("Sdk").is_some() || r.value("xmlns").is_some_and(|n| n.contains("msbuild")))
        })
}

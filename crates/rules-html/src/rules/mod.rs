//! The rules of the HTML pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`]. The rules are grouped in families: accessibility after WCAG 2.2 and WAI-ARIA
//! 1.2, security, conformance to the HTML Living Standard, obsolete features, and in the
//! strict tier search engine basics, performance and style.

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

mod aria;

// mods:begin
mod abstract_role;
mod active_mixed_content;
mod alt_says_image;
mod anchor_name;
mod area_without_alt;
mod aria_reference_missing;
mod autoplay_with_sound;
mod base_after_urls;
mod blank_target_opener;
mod blocking_head_script;
mod button_without_name;
mod cdn_without_integrity;
mod click_without_keyboard;
mod compatibility_mode_meta;
mod conditional_comment;
mod control_without_label;
mod credentials_in_url;
mod defer_without_src;
mod details_without_summary;
mod dimension_with_unit;
mod document_write;
mod duplicate_accesskey;
mod duplicate_attribute;
mod duplicate_class;
mod duplicate_id;
mod empty_aria_label;
mod empty_heading;
mod empty_page_title;
mod empty_url;
mod end_tag_with_attributes;
mod false_boolean_attribute;
mod fieldset_without_legend;
mod file_length;
mod form_posts_over_http;
mod frame_without_title;
mod head_element_in_body;
mod headers_reference_missing;
mod heading_level_skipped;
mod hidden_body;
mod hidden_focusable;
mod hover_without_focus;
mod html_without_lang;
mod image_button_without_alt;
mod image_without_dimensions;
mod img_without_alt;
mod inline_event_handler;
mod inline_script_syntax_error;
mod inline_style_attribute;
mod inline_style_syntax_error;
mod input_attribute_without_effect;
mod integrity_without_crossorigin;
mod invalid_aria_value;
mod invalid_autocomplete;
mod invalid_character_reference;
mod invalid_direction;
mod invalid_header_scope;
mod invalid_id;
mod invalid_language_tag;
mod javascript_url;
mod json_script_syntax_error;
mod label_on_generic;
mod label_several_controls;
mod label_target_missing;
mod label_target_not_labelable;
mod late_charset;
mod legacy_charset;
mod legacy_content_type_meta;
mod legacy_doctype;
mod link_without_name;
mod list_child_not_item;
mod list_item_outside_list;
mod long_title;
mod main_inside_section;
mod malformed_attribute_name;
mod meta_without_content;
mod missing_attribute_space;
mod missing_doctype;
mod misspelled_attribute;
mod mixed_srcset_descriptors;
mod nested_comment;
mod nested_form;
mod nested_interactive;
mod nesting_depth;
mod object_without_alternative;
mod obsolete_attribute;
mod obsolete_element;
mod page_without_description;
mod page_without_main;
mod page_without_title;
mod page_without_viewport;
mod passive_mixed_content;
mod password_in_query;
mod placeholder_as_label;
mod plugin_content;
mod positive_tabindex;
mod presentation_on_focusable;
mod presentational_attribute;
mod quote_in_unquoted_value;
mod redundant_role;
mod redundant_script_type;
mod redundant_style_type;
mod repeated_head_element;
mod role_missing_state;
mod sandbox_escape;
mod script_src_with_content;
mod secret_in_hidden_input;
mod self_closing_non_void;
mod several_main_landmarks;
mod several_selected_options;
mod several_top_headings;
mod srcset_without_sizes;
mod stray_end_tag;
mod string_evaluated_as_code;
mod svg_image_without_name;
mod table_without_headers;
mod template_autoescape_off;
mod template_request_value_safe;
mod term_outside_description_list;
mod timed_refresh;
mod todo_comment;
mod unclosed_element;
mod unescaped_request_value_in_template;
mod uninformative_alt;
mod unknown_aria_attribute;
mod unknown_button_type;
mod unknown_element;
mod unknown_input_type;
mod unknown_role;
mod unsafe_referrer_policy;
mod uppercase_tag_name;
mod usemap_without_hash;
mod vague_link_text;
mod video_without_captions;
mod viewport_blocks_zoom;
// mods:end

/// Every rule of the pack.
#[must_use]
#[allow(clippy::too_many_lines, reason = "a list of the rules, which reads best in one piece")]
pub fn all() -> Vec<Box<dyn Rule>> {
    vec![
        // rules:begin
        Box::new(abstract_role::AbstractRole::new()),
        Box::new(active_mixed_content::ActiveMixedContent::new()),
        Box::new(alt_says_image::AltSaysImage::new()),
        Box::new(anchor_name::AnchorName::new()),
        Box::new(area_without_alt::AreaWithoutAlt::new()),
        Box::new(aria_reference_missing::AriaReferenceMissing::new()),
        Box::new(autoplay_with_sound::AutoplayWithSound::new()),
        Box::new(base_after_urls::BaseAfterUrls::new()),
        Box::new(blank_target_opener::BlankTargetOpener::new()),
        Box::new(blocking_head_script::BlockingHeadScript::new()),
        Box::new(button_without_name::ButtonWithoutName::new()),
        Box::new(cdn_without_integrity::CdnWithoutIntegrity::new()),
        Box::new(click_without_keyboard::ClickWithoutKeyboard::new()),
        Box::new(compatibility_mode_meta::CompatibilityModeMeta::new()),
        Box::new(conditional_comment::ConditionalComment::new()),
        Box::new(control_without_label::ControlWithoutLabel::new()),
        Box::new(credentials_in_url::CredentialsInUrl::new()),
        Box::new(unescaped_request_value_in_template::UnescapedRequestValueInTemplate::new()),
        Box::new(defer_without_src::DeferWithoutSrc::new()),
        Box::new(details_without_summary::DetailsWithoutSummary::new()),
        Box::new(dimension_with_unit::DimensionWithUnit::new()),
        Box::new(document_write::DocumentWrite::new()),
        Box::new(duplicate_accesskey::DuplicateAccesskey::new()),
        Box::new(duplicate_attribute::DuplicateAttribute::new()),
        Box::new(duplicate_class::DuplicateClass::new()),
        Box::new(duplicate_id::DuplicateId::new()),
        Box::new(empty_aria_label::EmptyAriaLabel::new()),
        Box::new(empty_heading::EmptyHeading::new()),
        Box::new(empty_page_title::EmptyPageTitle::new()),
        Box::new(empty_url::EmptyUrl::new()),
        Box::new(end_tag_with_attributes::EndTagWithAttributes::new()),
        Box::new(false_boolean_attribute::FalseBooleanAttribute::new()),
        Box::new(fieldset_without_legend::FieldsetWithoutLegend::new()),
        Box::new(file_length::FileLength::new()),
        Box::new(form_posts_over_http::FormPostsOverHttp::new()),
        Box::new(frame_without_title::FrameWithoutTitle::new()),
        Box::new(head_element_in_body::HeadElementInBody::new()),
        Box::new(headers_reference_missing::HeadersReferenceMissing::new()),
        Box::new(heading_level_skipped::HeadingLevelSkipped::new()),
        Box::new(hidden_body::HiddenBody::new()),
        Box::new(hidden_focusable::HiddenFocusable::new()),
        Box::new(hover_without_focus::HoverWithoutFocus::new()),
        Box::new(html_without_lang::HtmlWithoutLang::new()),
        Box::new(image_button_without_alt::ImageButtonWithoutAlt::new()),
        Box::new(image_without_dimensions::ImageWithoutDimensions::new()),
        Box::new(img_without_alt::ImgWithoutAlt::new()),
        Box::new(inline_event_handler::InlineEventHandler::new()),
        Box::new(inline_script_syntax_error::InlineScriptSyntaxError::new()),
        Box::new(inline_style_attribute::InlineStyleAttribute::new()),
        Box::new(inline_style_syntax_error::InlineStyleSyntaxError::new()),
        Box::new(input_attribute_without_effect::InputAttributeWithoutEffect::new()),
        Box::new(integrity_without_crossorigin::IntegrityWithoutCrossorigin::new()),
        Box::new(invalid_aria_value::InvalidAriaValue::new()),
        Box::new(invalid_autocomplete::InvalidAutocomplete::new()),
        Box::new(invalid_character_reference::InvalidCharacterReference::new()),
        Box::new(invalid_direction::InvalidDirection::new()),
        Box::new(invalid_header_scope::InvalidHeaderScope::new()),
        Box::new(invalid_id::InvalidId::new()),
        Box::new(invalid_language_tag::InvalidLanguageTag::new()),
        Box::new(javascript_url::JavascriptUrl::new()),
        Box::new(json_script_syntax_error::JsonScriptSyntaxError::new()),
        Box::new(label_on_generic::LabelOnGeneric::new()),
        Box::new(label_several_controls::LabelSeveralControls::new()),
        Box::new(label_target_missing::LabelTargetMissing::new()),
        Box::new(label_target_not_labelable::LabelTargetNotLabelable::new()),
        Box::new(late_charset::LateCharset::new()),
        Box::new(legacy_charset::LegacyCharset::new()),
        Box::new(legacy_content_type_meta::LegacyContentTypeMeta::new()),
        Box::new(legacy_doctype::LegacyDoctype::new()),
        Box::new(link_without_name::LinkWithoutName::new()),
        Box::new(list_child_not_item::ListChildNotItem::new()),
        Box::new(list_item_outside_list::ListItemOutsideList::new()),
        Box::new(long_title::LongTitle::new()),
        Box::new(main_inside_section::MainInsideSection::new()),
        Box::new(malformed_attribute_name::MalformedAttributeName::new()),
        Box::new(meta_without_content::MetaWithoutContent::new()),
        Box::new(missing_attribute_space::MissingAttributeSpace::new()),
        Box::new(missing_doctype::MissingDoctype::new()),
        Box::new(misspelled_attribute::MisspelledAttribute::new()),
        Box::new(mixed_srcset_descriptors::MixedSrcsetDescriptors::new()),
        Box::new(nested_comment::NestedComment::new()),
        Box::new(nested_form::NestedForm::new()),
        Box::new(nested_interactive::NestedInteractive::new()),
        Box::new(nesting_depth::NestingDepth::new()),
        Box::new(object_without_alternative::ObjectWithoutAlternative::new()),
        Box::new(obsolete_attribute::ObsoleteAttribute::new()),
        Box::new(obsolete_element::ObsoleteElement::new()),
        Box::new(page_without_description::PageWithoutDescription::new()),
        Box::new(page_without_main::PageWithoutMain::new()),
        Box::new(page_without_title::PageWithoutTitle::new()),
        Box::new(page_without_viewport::PageWithoutViewport::new()),
        Box::new(passive_mixed_content::PassiveMixedContent::new()),
        Box::new(password_in_query::PasswordInQuery::new()),
        Box::new(placeholder_as_label::PlaceholderAsLabel::new()),
        Box::new(plugin_content::PluginContent::new()),
        Box::new(positive_tabindex::PositiveTabindex::new()),
        Box::new(presentation_on_focusable::PresentationOnFocusable::new()),
        Box::new(presentational_attribute::PresentationalAttribute::new()),
        Box::new(quote_in_unquoted_value::QuoteInUnquotedValue::new()),
        Box::new(redundant_role::RedundantRole::new()),
        Box::new(redundant_script_type::RedundantScriptType::new()),
        Box::new(redundant_style_type::RedundantStyleType::new()),
        Box::new(repeated_head_element::RepeatedHeadElement::new()),
        Box::new(role_missing_state::RoleMissingState::new()),
        Box::new(sandbox_escape::SandboxEscape::new()),
        Box::new(script_src_with_content::ScriptSrcWithContent::new()),
        Box::new(secret_in_hidden_input::SecretInHiddenInput::new()),
        Box::new(self_closing_non_void::SelfClosingNonVoid::new()),
        Box::new(several_main_landmarks::SeveralMainLandmarks::new()),
        Box::new(several_selected_options::SeveralSelectedOptions::new()),
        Box::new(several_top_headings::SeveralTopHeadings::new()),
        Box::new(srcset_without_sizes::SrcsetWithoutSizes::new()),
        Box::new(stray_end_tag::StrayEndTag::new()),
        Box::new(string_evaluated_as_code::StringEvaluatedAsCode::new()),
        Box::new(svg_image_without_name::SvgImageWithoutName::new()),
        Box::new(table_without_headers::TableWithoutHeaders::new()),
        Box::new(template_autoescape_off::TemplateAutoescapeOff::new()),
        Box::new(template_request_value_safe::TemplateRequestValueSafe::new()),
        Box::new(term_outside_description_list::TermOutsideDescriptionList::new()),
        Box::new(timed_refresh::TimedRefresh::new()),
        Box::new(todo_comment::TodoComment::new()),
        Box::new(unclosed_element::UnclosedElement::new()),
        Box::new(uninformative_alt::UninformativeAlt::new()),
        Box::new(unknown_aria_attribute::UnknownAriaAttribute::new()),
        Box::new(unknown_button_type::UnknownButtonType::new()),
        Box::new(unknown_element::UnknownElement::new()),
        Box::new(unknown_input_type::UnknownInputType::new()),
        Box::new(unknown_role::UnknownRole::new()),
        Box::new(unsafe_referrer_policy::UnsafeReferrerPolicy::new()),
        Box::new(uppercase_tag_name::UppercaseTagName::new()),
        Box::new(usemap_without_hash::UsemapWithoutHash::new()),
        Box::new(vague_link_text::VagueLinkText::new()),
        Box::new(video_without_captions::VideoWithoutCaptions::new()),
        Box::new(viewport_blocks_zoom::ViewportBlocksZoom::new()), // rules:end
    ]
}

/// Metadata of a rule in the `tx0/html` package, at version 1, with integer parameters
/// given as name, default and description.
fn info(name: &str, tier: Tier, tags: &[&str], summary: &str, params: &[(&str, i64, &str)]) -> RuleInfo {
    RuleInfo {
        id: format!("tx0/html:{name}"),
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

/// Whether an element can take keyboard focus as written: links with `href`, form
/// controls that are not disabled or hidden, elements with a `tabindex` of zero or more,
/// `summary`, editable elements, and media with controls.
fn focusable(element: &El) -> bool {
    if let Some(index) = element.value("tabindex") {
        return index.parse::<i64>().is_ok_and(|i| i >= 0);
    }
    if element.has("disabled") {
        return false;
    }
    match element.name.as_str() {
        "a" | "area" => element.bound("href"),
        "button" | "select" | "textarea" | "summary" | "iframe" => true,
        "input" => element.input_type().is_some_and(|t| t != "hidden"),
        "audio" | "video" => element.has("controls"),
        _ => element.value("contenteditable").is_some_and(|v| v.is_empty() || v.eq_ignore_ascii_case("true")),
    }
}

/// Whether an element is interactive content in the sense of the HTML content model,
/// which may not be nested inside a link or button.
fn interactive(element: &El) -> bool {
    match element.name.as_str() {
        "a" => element.bound("href"),
        "button" | "details" | "embed" | "iframe" | "label" | "select" | "textarea" => true,
        "input" => element.input_type().is_some_and(|t| t != "hidden"),
        "audio" | "video" => element.has("controls"),
        "img" | "object" => element.has("usemap"),
        _ => false,
    }
}

/// Whether a URL leaves the page's origin for a known other host: it starts with a scheme
/// and `//`, or with `//`.
fn absolute_http(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("//")
}

/// The words of a token list attribute such as `rel` or `class`, in lowercase.
fn tokens(value: &str) -> Vec<String> {
    value.split_ascii_whitespace().map(str::to_ascii_lowercase).collect()
}

//! The rules of the CSS packs, one module per rule, shared by CSS, SCSS and Less.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`]. The families: validity of properties, values, selectors and at-rules after the
//! CSS specifications, mistakes of the cascade, security, accessibility, and in the strict
//! tier specificity, performance and style.

use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_rule::Rule;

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
mod box_model_size;
mod calc_single_value;
mod color_function_arguments;
mod content_on_element;
mod css_expression;
mod custom_property_without_var;
mod debug_directive;
mod deep_combinator;
mod deprecated_property;
mod double_slash_comment;
mod duplicate_declaration;
mod duplicate_font_name;
mod duplicate_import;
mod duplicate_keyframes;
mod duplicate_selector;
mod duplicate_selector_in_list;
mod empty_block;
mod empty_comment;
mod empty_selector_in_list;
mod empty_value;
mod file_length;
mod float_with_absolute_position;
mod focus_outline_removed;
mod font_face_missing_descriptor;
mod font_face_without_display;
mod font_family_without_generic;
mod fractional_z_index;
mod grid_areas_not_rectangular;
mod id_selector;
mod ignored_by_display;
mod import_in_css;
mod important_declaration;
mod important_in_keyframes;
mod important_overuse;
mod insecure_url_in_css;
mod invalid_hex_color;
mod invalid_keyframe_selector;
mod invalid_keyword_value;
mod large_z_index;
mod late_charset;
mod late_import;
mod legacy_gradient_direction;
mod legacy_ie_filter;
mod legacy_ie_hack;
mod long_hex_color;
mod longhands_to_shorthand;
mod malformed_charset;
mod media_query_missing_space;
mod missing_semicolon;
mod negative_value_not_allowed;
mod nesting_depth;
mod obsolete_vendor_prefix;
mod parent_selector_at_root;
mod prefixed_without_standard;
mod property_set_twice;
mod qualified_class_selector;
mod qualified_id_selector;
mod redundant_shorthand_values;
mod sass_import_deprecated;
mod script_url_in_css;
mod selector_depth;
mod shorthand_overrides_longhand;
mod single_colon_pseudo_element;
mod standard_before_prefixed;
mod todo_comment;
mod transition_all;
mod unitless_length;
mod unitless_time;
mod universal_key_selector;
mod unknown_annotation;
mod unknown_at_rule;
mod unknown_color_name;
mod unknown_function;
mod unknown_media_feature;
mod unknown_property;
mod unknown_pseudo_class;
mod unknown_pseudo_element;
mod unknown_unit;
mod unneeded_vendor_prefix;
mod unspaced_calc_operator;
mod uppercase_hex_color;
mod var_without_dashes;
mod zero_with_unit;
// mods:end

/// Every rule of the packs.
#[must_use]
#[allow(clippy::too_many_lines, reason = "a list of the rules, which reads best in one piece")]
pub fn all() -> Vec<Box<dyn Rule>> {
    vec![
        // rules:begin
        Box::new(box_model_size::BoxModelSize::new()),
        Box::new(calc_single_value::CalcSingleValue::new()),
        Box::new(color_function_arguments::ColorFunctionArguments::new()),
        Box::new(content_on_element::ContentOnElement::new()),
        Box::new(css_expression::CssExpression::new()),
        Box::new(custom_property_without_var::CustomPropertyWithoutVar::new()),
        Box::new(debug_directive::DebugDirective::new()),
        Box::new(deep_combinator::DeepCombinator::new()),
        Box::new(deprecated_property::DeprecatedProperty::new()),
        Box::new(double_slash_comment::DoubleSlashComment::new()),
        Box::new(duplicate_declaration::DuplicateDeclaration::new()),
        Box::new(duplicate_font_name::DuplicateFontName::new()),
        Box::new(duplicate_import::DuplicateImport::new()),
        Box::new(duplicate_keyframes::DuplicateKeyframes::new()),
        Box::new(duplicate_selector::DuplicateSelector::new()),
        Box::new(duplicate_selector_in_list::DuplicateSelectorInList::new()),
        Box::new(empty_block::EmptyBlock::new()),
        Box::new(empty_comment::EmptyComment::new()),
        Box::new(empty_selector_in_list::EmptySelectorInList::new()),
        Box::new(empty_value::EmptyValue::new()),
        Box::new(file_length::FileLength::new()),
        Box::new(float_with_absolute_position::FloatWithAbsolutePosition::new()),
        Box::new(focus_outline_removed::FocusOutlineRemoved::new()),
        Box::new(font_face_missing_descriptor::FontFaceMissingDescriptor::new()),
        Box::new(font_face_without_display::FontFaceWithoutDisplay::new()),
        Box::new(font_family_without_generic::FontFamilyWithoutGeneric::new()),
        Box::new(fractional_z_index::FractionalZIndex::new()),
        Box::new(grid_areas_not_rectangular::GridAreasNotRectangular::new()),
        Box::new(id_selector::IdSelector::new()),
        Box::new(ignored_by_display::IgnoredByDisplay::new()),
        Box::new(import_in_css::ImportInCss::new()),
        Box::new(important_declaration::ImportantDeclaration::new()),
        Box::new(important_in_keyframes::ImportantInKeyframes::new()),
        Box::new(important_overuse::ImportantOveruse::new()),
        Box::new(insecure_url_in_css::InsecureUrlInCss::new()),
        Box::new(invalid_hex_color::InvalidHexColor::new()),
        Box::new(invalid_keyframe_selector::InvalidKeyframeSelector::new()),
        Box::new(invalid_keyword_value::InvalidKeywordValue::new()),
        Box::new(large_z_index::LargeZIndex::new()),
        Box::new(late_charset::LateCharset::new()),
        Box::new(late_import::LateImport::new()),
        Box::new(legacy_gradient_direction::LegacyGradientDirection::new()),
        Box::new(legacy_ie_filter::LegacyIeFilter::new()),
        Box::new(legacy_ie_hack::LegacyIeHack::new()),
        Box::new(long_hex_color::LongHexColor::new()),
        Box::new(longhands_to_shorthand::LonghandsToShorthand::new()),
        Box::new(malformed_charset::MalformedCharset::new()),
        Box::new(media_query_missing_space::MediaQueryMissingSpace::new()),
        Box::new(missing_semicolon::MissingSemicolon::new()),
        Box::new(negative_value_not_allowed::NegativeValueNotAllowed::new()),
        Box::new(nesting_depth::NestingDepth::new()),
        Box::new(obsolete_vendor_prefix::ObsoleteVendorPrefix::new()),
        Box::new(parent_selector_at_root::ParentSelectorAtRoot::new()),
        Box::new(prefixed_without_standard::PrefixedWithoutStandard::new()),
        Box::new(property_set_twice::PropertySetTwice::new()),
        Box::new(qualified_class_selector::QualifiedClassSelector::new()),
        Box::new(qualified_id_selector::QualifiedIdSelector::new()),
        Box::new(redundant_shorthand_values::RedundantShorthandValues::new()),
        Box::new(sass_import_deprecated::SassImportDeprecated::new()),
        Box::new(script_url_in_css::ScriptUrlInCss::new()),
        Box::new(selector_depth::SelectorDepth::new()),
        Box::new(shorthand_overrides_longhand::ShorthandOverridesLonghand::new()),
        Box::new(single_colon_pseudo_element::SingleColonPseudoElement::new()),
        Box::new(standard_before_prefixed::StandardBeforePrefixed::new()),
        Box::new(todo_comment::TodoComment::new()),
        Box::new(transition_all::TransitionAll::new()),
        Box::new(unitless_length::UnitlessLength::new()),
        Box::new(unitless_time::UnitlessTime::new()),
        Box::new(universal_key_selector::UniversalKeySelector::new()),
        Box::new(unknown_annotation::UnknownAnnotation::new()),
        Box::new(unknown_at_rule::UnknownAtRule::new()),
        Box::new(unknown_color_name::UnknownColorName::new()),
        Box::new(unknown_function::UnknownFunction::new()),
        Box::new(unknown_media_feature::UnknownMediaFeature::new()),
        Box::new(unknown_property::UnknownProperty::new()),
        Box::new(unknown_pseudo_class::UnknownPseudoClass::new()),
        Box::new(unknown_pseudo_element::UnknownPseudoElement::new()),
        Box::new(unknown_unit::UnknownUnit::new()),
        Box::new(unneeded_vendor_prefix::UnneededVendorPrefix::new()),
        Box::new(unspaced_calc_operator::UnspacedCalcOperator::new()),
        Box::new(uppercase_hex_color::UppercaseHexColor::new()),
        Box::new(var_without_dashes::VarWithoutDashes::new()),
        Box::new(zero_with_unit::ZeroWithUnit::new()), // rules:end
    ]
}

/// Metadata of a rule in the `tx0/css` package, at version 1, with integer parameters
/// given as name, default and description.
fn info(name: &str, tier: Tier, tags: &[&str], summary: &str, params: &[(&str, i64, &str)]) -> RuleInfo {
    RuleInfo {
        id: format!("tx0/css:{name}"),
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

/// Whether two names differ by one inserted, removed or replaced letter, or by two
/// neighboring letters swapped.
fn one_edit(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a == b || a.len().abs_diff(b.len()) > 1 || a.len() < 4 {
        return false;
    }
    let prefix = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (ra, rb) = (&a[prefix..], &b[prefix..]);
    match ra.len().cmp(&rb.len()) {
        std::cmp::Ordering::Equal => {
            ra[1..] == rb[1..] || (ra.len() >= 2 && ra[0] == rb[1] && ra[1] == rb[0] && ra[2..] == rb[2..])
        }
        std::cmp::Ordering::Greater => ra[1..] == *rb,
        std::cmp::Ordering::Less => *ra == rb[1..],
    }
}

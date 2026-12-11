//! The rules about what CSS accepts: properties, values, units, selectors and at-rules
//! that browsers drop.

mod common;

use common::{count, count_in, example, example_in};
use tx0_css::Dialect;

#[test]
fn unknown_property() {
    example(
        "unknown-property",
        r#"
.a {
  colr: red; /* want "`colr` is not a CSS property; `color` was probably meant" */
  text-algin: center; /* want "`text-align` was probably meant" */
  color: red;
  -webkit-font-smoothing: antialiased;
  --brand: blue;
}
@font-face { font-family: X; src: url(x.woff2); font-display: swap; }
"#,
    );
}

#[test]
fn unknown_unit() {
    example(
        "unknown-unit",
        r#"
.a {
  width: 10pxx; /* want "`pxx` is not a CSS unit" */
  transition: opacity 2sec; /* want "`sec` is not a CSS unit" */
  height: 50vh;
  margin: 1.5rem 2ch;
}
li:nth-child(2n+1) { color: red; }
"#,
    );
}

#[test]
fn invalid_hex_color() {
    example(
        "invalid-hex-color",
        r#"
.a { color: #ff00f; } /* want "`#ff00f` is not a hex color" */
.b { color: #ggg; } /* want "`#ggg` is not a hex color" */
.c { color: #fff; background: #11223344; }
"#,
    );
}

#[test]
fn important_in_keyframes() {
    example(
        "important-in-keyframes",
        r#"
@keyframes fade {
  from { opacity: 0 !important; } /* want "are ignored" */
  to { opacity: 1; }
}
.a { opacity: 1 !important; }
"#,
    );
}

#[test]
fn unknown_pseudo_class() {
    example(
        "unknown-pseudo-class",
        r#"
a:hovr { color: red; } /* want "`:hovr` is not a pseudo-class" */
a:hover, input:focus-visible, li:nth-child(2) { color: blue; }
input::-webkit-input-placeholder { color: gray; }
"#,
    );
}

#[test]
fn unknown_pseudo_element() {
    example(
        "unknown-pseudo-element",
        r#"
p::befor { content: ""; } /* want "`::befor` is not a pseudo-element" */
p::before, p::first-line, ::selection { color: red; }
"#,
    );
}

#[test]
fn single_colon_pseudo_element() {
    example(
        "single-colon-pseudo-element",
        r#"
.clearfix:after { content: ""; display: table; } /* want "write `::after`" */
.clearfix::before { content: ""; }
"#,
    );
}

#[test]
fn unknown_at_rule() {
    example(
        "unknown-at-rule",
        r#"
@medai screen { .a { color: red; } } /* want "`@medai` is not a CSS at-rule" */
@media screen { .a { color: blue; } }
"#,
    );
    assert_eq!(count_in(Dialect::SCSS, "unknown-at-rule", "@include x;\n@mixin x { color: red; }\n"), 0);
}

#[test]
fn unknown_media_feature() {
    example(
        "unknown-media-feature",
        r#"
@media (max-widht: 600px) { .a { color: red; } } /* want "`max-widht` is not a media feature" */
@media (max-width: 600px) and (prefers-reduced-motion: reduce) { .a { color: blue; } }
"#,
    );
}

#[test]
fn unspaced_calc_operator() {
    example(
        "unspaced-calc-operator",
        r#"
.a { width: calc(100%-10px); } /* want "put spaces around the operator" */
.b { width: calc(100% - 10px); margin: calc(-1 * 4px); }
"#,
    );
}

#[test]
fn unknown_color_name() {
    example(
        "unknown-color-name",
        r#"
.a { color: bleu; } /* want "`bleu` is not a color" */
.b { color: rebeccapurple; background-color: transparent; border-color: currentColor; }
"#,
    );
}

#[test]
fn var_without_dashes() {
    example(
        "var-without-dashes",
        r#"
.a { color: var(primary); } /* want "needs a custom property name" */
.b { color: var(--primary, red); }
"#,
    );
}

#[test]
fn custom_property_without_var() {
    example(
        "custom-property-without-var",
        r#"
.a { color: --primary; } /* want "write `var(--primary)`" */
.b { color: var(--primary); transition-property: --angle; }
"#,
    );
}

#[test]
fn legacy_gradient_direction() {
    example(
        "legacy-gradient-direction",
        r#"
.a { background: linear-gradient(top, #fff, #000); } /* want "the direction needs `to`" */
.b { background: linear-gradient(to bottom, #fff, #000); }
.c { background: -webkit-linear-gradient(top, #fff, #000); }
"#,
    );
}

#[test]
fn css_expression() {
    example(
        "css-expression",
        r#"
.a { width: expression(document.body.clientWidth > 800 ? "800px" : "auto"); } /* want "runs script" */
.b { width: 800px; }
"#,
    );
}

#[test]
fn script_url_in_css() {
    example(
        "script-url-in-css",
        r#"
.a { background: url("javascript:alert(1)"); } /* want "the URL runs script" */
.b { background: url(img/a.png); }
"#,
    );
}

#[test]
fn insecure_url_in_css() {
    example(
        "insecure-url-in-css",
        r#"
.a { background: url(http://cdn.example-host.net/bg.png); } /* want "over unencrypted HTTP" */
.b { background: url(https://cdn.example-host.net/bg.png); }
.c { background: url("http://localhost:8080/x.png"); }
"#,
    );
}

#[test]
fn late_import() {
    example(
        "late-import",
        r#"
@charset "UTF-8";
@import url("base.css");
.a { color: red; }
@import url("late.css"); /* want "`@import` after other rules is ignored" */
"#,
    );
}

#[test]
fn late_charset() {
    example(
        "late-charset",
        r#".a { color: red; }
@charset "UTF-8"; /* want "only at the very start" */
"#,
    );
    assert_eq!(count("late-charset", "@charset \"UTF-8\";\n.a { color: red; }\n"), 0);
}

#[test]
fn malformed_charset() {
    assert_eq!(count("malformed-charset", "@charset 'UTF-8';\n.a { color: red; }\n"), 1);
    assert_eq!(count("malformed-charset", "@charset  \"UTF-8\";\n"), 1);
    assert_eq!(count("malformed-charset", "@charset \"UTF-8\";\n"), 0);
}

#[test]
fn invalid_keyword_value() {
    example(
        "invalid-keyword-value",
        r#"
.a { display: flexbox; } /* want "`display` does not take `flexbox`" */
.b { vertical-align: center; } /* want "does not take `center`" */
.c { display: inline-flex; position: sticky; text-align: start; }
"#,
    );
}

#[test]
fn negative_value_not_allowed() {
    example(
        "negative-value-not-allowed",
        r#"
.a { padding: 4px -8px; } /* want "`padding` cannot be negative" */
.b { margin: -8px; width: calc(100% - 8px); }
"#,
    );
}

#[test]
fn fractional_z_index() {
    example(
        "fractional-z-index",
        r#"
.a { z-index: 1.5; } /* want "takes integers only" */
.b { z-index: 10; }
"#,
    );
}

#[test]
fn font_face_missing_descriptor() {
    example(
        "font-face-missing-descriptor",
        r#"
@font-face { font-family: "Inter"; } /* want "has no `src`" */
@font-face { font-family: "Inter"; src: url(inter.woff2); }
"#,
    );
}

#[test]
fn invalid_keyframe_selector() {
    example(
        "invalid-keyframe-selector",
        r#"
@keyframes pulse {
  from { opacity: 0; }
  50 { opacity: .5; } /* want "`50` is not a keyframe selector" */
  to { opacity: 1; }
}
"#,
    );
}

#[test]
fn media_query_missing_space() {
    example(
        "media-query-missing-space",
        r#"
@media screen and(max-width: 600px) { .a { color: red; } } /* want "put a space after `and`" */
@media screen and (max-width: 600px) { .a { color: blue; } }
"#,
    );
}

#[test]
fn empty_value() {
    example(
        "empty-value",
        r#"
.a { color: ; } /* want "`color` has no value" */
.b { --empty: ; color: red; }
"#,
    );
}

#[test]
fn missing_semicolon() {
    example(
        "missing-semicolon",
        r#"
.a {
  color: red /* want "a `;` is missing before `margin`" */
  margin: 0;
}
.b { filter: progid:DXImageTransform.Microsoft.gradient(enabled=false); }
"#,
    );
}

#[test]
fn empty_selector_in_list() {
    example(
        "empty-selector-in-list",
        r#"
.a, , .b { color: red; } /* want "has an empty entry" */
.c, .d { color: blue; }
"#,
    );
}

#[test]
fn deep_combinator() {
    example(
        "deep-combinator",
        r#"
.host /deep/ .inner { color: red; } /* want "were removed from CSS" */
.host .inner { color: blue; }
"#,
    );
}

#[test]
fn double_slash_comment() {
    assert_eq!(count("double-slash-comment", "// old\n.a { color: red; }\n"), 1);
    assert_eq!(count("double-slash-comment", ".a {\n  // old\n  color: red;\n}\n"), 1);
    assert_eq!(count("double-slash-comment", "/* a comment */\n.a { color: red; }\n"), 0);
    assert_eq!(count_in(Dialect::SCSS, "double-slash-comment", "// fine\n.a { color: red; }\n"), 0);
}

#[test]
fn unknown_annotation() {
    example(
        "unknown-annotation",
        r#"
.a { color: red !imporant; } /* want "`!imporant` is not an annotation" */
.b { color: red !important; }
"#,
    );
    assert_eq!(count_in(Dialect::SCSS, "unknown-annotation", "$a: 1 !default;\n"), 0);
}

#[test]
fn grid_areas_not_rectangular() {
    example(
        "grid-areas-not-rectangular",
        r#"
.a { grid-template-areas: "head head" "side main main"; } /* want "different numbers of cells" */
.b { grid-template-areas: "a b" "b a"; } /* want "is not a rectangle" */
.c { grid-template-areas: "head head" "side main" ". foot"; }
"#,
    );
}

#[test]
fn unknown_function() {
    example(
        "unknown-function",
        r#"
.a { color: rbg(0, 0, 0); } /* want "`rbg()` is not a CSS function" */
.b { color: rgb(0 0 0 / 50%); width: clamp(1rem, 2vw, 3rem); background: color-mix(in srgb, red, blue); }
.c { color: theme(colors.blue.500); background: -webkit-gradient(linear, left top, left bottom, from(#fff), to(#000)); }
.d { color: from(#fff); } /* want "`from()` is not a CSS function" */
"#,
    );
}

#[test]
fn content_on_element() {
    example(
        "content-on-element",
        r#"
.badge { content: "new"; } /* want "shows only on" */
.badge::after { content: "new"; }
"#,
    );
}

#[test]
fn unitless_time() {
    example(
        "unitless-time",
        r#"
.a { transition-duration: 300; } /* want "needs a unit" */
.b { transition-duration: 300ms; animation-delay: 0; }
"#,
    );
}

#[test]
fn unitless_length() {
    example(
        "unitless-length",
        r#"
.a { width: 100; } /* want "`width` needs a unit" */
.b { width: 0; line-height: 1.5; z-index: 2; }
"#,
    );
}

#[test]
fn color_function_arguments() {
    example(
        "color-function-arguments",
        r#"
.a { color: rgb(255, 0); } /* want "has 2 components" */
.b { color: rgb(255, 0, 0); background: rgba(0, 0, 0, .5); border-color: rgb(0 0 0 / 50%); }
"#,
    );
}

#[test]
fn parent_selector_at_root() {
    example_in(
        Dialect::SCSS,
        "parent-selector-at-root",
        r#"
&.active { color: red; } // want "has no parent"
.nav { &.active { color: blue; } }
"#,
    );
}

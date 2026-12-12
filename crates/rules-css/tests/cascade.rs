//! The rules about the cascade, duplication, prefixes, preprocessors and the strict rules
//! about specificity, performance and style.

mod common;

use common::{count, count_in, example, example_in, rule};
use tx0_css::Dialect;
use tx0_rule::testing::run;

#[test]
fn duplicate_declaration() {
    example(
        "duplicate-declaration",
        r#"
.a {
  color: red;
  margin: 0;
  color: red; /* want "`color: red` is declared above already" */
}
"#,
    );
}

#[test]
fn property_set_twice() {
    example(
        "property-set-twice",
        r#"
.a {
  color: red;
  margin: 0;
  color: blue; /* want "`color` is set above already" */
}
.b { display: -webkit-box; display: flex; }
.c { background: #fff; background: rgba(255, 255, 255, .5); }
"#,
    );
}

#[test]
fn shorthand_overrides_longhand() {
    example(
        "shorthand-overrides-longhand",
        r#"
.a {
  padding-top: 4px;
  padding: 0; /* want "`padding` resets `padding-top`" */
}
.b { padding: 0; padding-top: 4px; }
"#,
    );
}

#[test]
fn empty_block() {
    example(
        "empty-block",
        r#"
.a {} /* want "the block is empty" */
.b { /* filled by a theme */ }
.c { color: red; }
"#,
    );
}

#[test]
fn duplicate_selector() {
    example(
        "duplicate-selector",
        r#"
.card { color: red; }
.title { margin: 0; }
.card { padding: 0; } /* want "`.card` has a rule above already" */
@media print { .card { color: black; } }
"#,
    );
}

#[test]
fn duplicate_selector_in_list() {
    example(
        "duplicate-selector-in-list",
        r#"
.a, .b, .a { color: red; } /* want "`.a` is in the list already" */
.c, .d { color: blue; }
"#,
    );
}

#[test]
fn duplicate_font_name() {
    example(
        "duplicate-font-name",
        r#"
.a { font-family: Arial, Helvetica, "Arial", sans-serif; } /* want "the font `arial` is listed twice" */
.b { font-family: Arial, sans-serif; }
"#,
    );
}

#[test]
fn font_family_without_generic() {
    example(
        "font-family-without-generic",
        r#"
.a { font-family: "Inter", Arial; } /* want "no generic family" */
.b { font-family: "Inter", Arial, sans-serif; }
.icon { font-family: "Font Awesome 6 Free"; }
"#,
    );
}

#[test]
fn important_declaration() {
    example(
        "important-declaration",
        r#"
.a { color: red !important; } /* want "overrides the cascade" */
.b { color: red; }
"#,
    );
}

#[test]
fn important_overuse() {
    let many = ".a { color: red !important; }\n".repeat(11);
    assert_eq!(count("important-overuse", &many), 1);
    assert_eq!(count("important-overuse", &".a { color: red !important; }\n".repeat(10)), 0);
}

#[test]
fn unneeded_vendor_prefix() {
    example(
        "unneeded-vendor-prefix",
        r#"
.a { -webkit-border-radius: 4px; border-radius: 4px; } /* want "support `border-radius` without the prefix" */
.b { -webkit-tap-highlight-color: transparent; }
"#,
    );
}

#[test]
fn prefixed_without_standard() {
    example(
        "prefixed-without-standard",
        r#"
.a { -webkit-transition: opacity .2s; } /* want "has no `transition` beside it" */
.b { -webkit-transition: opacity .2s; transition: opacity .2s; }
.c { -webkit-appearance: none; }
"#,
    );
}

#[test]
fn standard_before_prefixed() {
    example(
        "standard-before-prefixed",
        r#"
.a { transition: opacity .2s; -webkit-transition: opacity .2s; } /* want "comes after `transition`" */
.b { -webkit-transition: opacity .2s; transition: opacity .2s; }
"#,
    );
}

#[test]
fn id_selector() {
    example(
        "id-selector",
        r#"
#header .logo { color: red; } /* want "hard to override" */
.header .logo { color: blue; }
"#,
    );
}

#[test]
fn qualified_id_selector() {
    example(
        "qualified-id-selector",
        r#"
div#main { margin: 0; } /* want "only raises specificity" */
#main { margin: 0; }
"#,
    );
}

#[test]
fn qualified_class_selector() {
    example(
        "qualified-class-selector",
        r#"
div.card { margin: 0; } /* want "only raises specificity" */
.card { margin: 0; }
.a.b { margin: 0; }
"#,
    );
}

#[test]
fn universal_key_selector() {
    example(
        "universal-key-selector",
        r#"
.nav * { margin: 0; } /* want "tested against every element" */
* { box-sizing: border-box; }
"#,
    );
}

#[test]
fn selector_depth() {
    example(
        "selector-depth",
        r#"
.a .b .c .d .e { color: red; } /* want "has 5 parts, more than 4" */
.a > .b .c .d { color: blue; }
"#,
    );
}

#[test]
fn nesting_depth() {
    let deep = ".a { .b { .c { .d { .e { color: red; } } } } }\n";
    assert_eq!(count_in(Dialect::SCSS, "nesting-depth", deep), 1);
    assert_eq!(count_in(Dialect::SCSS, "nesting-depth", ".a { .b { .c { .d { color: red; } } } }\n"), 0);
}

#[test]
fn focus_outline_removed() {
    example(
        "focus-outline-removed",
        r#"
button:focus { outline: none; } /* want "nothing else shows focus" */
a:focus { outline: 0; box-shadow: 0 0 0 2px blue; }
"#,
    );
    // Focus shown to keyboard users only, the way `:focus-visible` is meant for.
    assert_eq!(
        count_in(
            Dialect::CSS,
            "focus-outline-removed",
            ":focus { outline: none }\n:focus-visible { outline: 2px solid var(--ring) }\n"
        ),
        0
    );
    assert_eq!(
        count_in(Dialect::CSS, "focus-outline-removed", "a:focus:not(:focus-visible) { outline: none }\n"),
        0
    );
    let same = ".btn:focus { outline: 0 }\n.btn:focus-visible { outline: 2px solid }\n";
    assert_eq!(count_in(Dialect::CSS, "focus-outline-removed", same), 0);
    // A focus style for another element does not help this one.
    let other = ".btn:focus { outline: 0 }\n.link:focus-visible { outline: 2px solid }\n";
    assert_eq!(count_in(Dialect::CSS, "focus-outline-removed", other), 1);
}

#[test]
fn ignored_by_display() {
    example(
        "ignored-by-display",
        r#"
.a {
  display: inline;
  width: 100px; /* want "`width` has no effect" */
}
.b { display: inline-block; width: 100px; }
/* replaced elements take a size and margins when inline */
img.avatar { display: inline; height: 32px; margin-top: 4px; }
.form > input { display: inline; width: 10em; }
"#,
    );
}

#[test]
fn float_with_absolute_position() {
    example(
        "float-with-absolute-position",
        r#"
.a {
  position: absolute;
  float: left; /* want "`float` has no effect" */
}
.b { position: relative; float: left; }
"#,
    );
}

#[test]
fn legacy_ie_hack() {
    example(
        "legacy-ie-hack",
        r#"
.a {
  *zoom: 1; /* want "targets old Internet Explorer" */
  color: red;
}
* html .b { height: 1%; } /* want "`* html` targets old Internet Explorer" */
"#,
    );
}

#[test]
fn legacy_ie_filter() {
    example(
        "legacy-ie-filter",
        r#"
.a { filter: progid:DXImageTransform.Microsoft.Alpha(Opacity=50); } /* want "only old Internet Explorer" */
.b { filter: blur(2px); }
"#,
    );
}

#[test]
fn import_in_css() {
    example(
        "import-in-css",
        r#"
@import url("theme.css"); /* want "delays loading" */
.a { color: red; }
"#,
    );
}

#[test]
fn duplicate_import() {
    example(
        "duplicate-import",
        r#"
@import "a.css";
@import "b.css";
@import "a.css"; /* want "is imported above already" */
"#,
    );
}

#[test]
fn large_z_index() {
    example(
        "large-z-index",
        r#"
.a { z-index: 99999; } /* want "is above 1000" */
.b { z-index: 10; }
"#,
    );
}

#[test]
fn font_face_without_display() {
    example(
        "font-face-without-display",
        r#"
@font-face { font-family: "Inter"; src: url(inter.woff2); } /* want "text stays invisible" */
@font-face { font-family: "Inter"; src: url(inter.woff2); font-display: swap; }
"#,
    );
}

#[test]
fn duplicate_keyframes() {
    example(
        "duplicate-keyframes",
        r#"
@keyframes spin { to { transform: rotate(1turn); } }
@keyframes spin { to { transform: rotate(-1turn); } } /* want "is defined above already" */
"#,
    );
}

#[test]
fn calc_single_value() {
    example(
        "calc-single-value",
        r#"
.a { width: calc(10px); } /* want "computes nothing" */
.b { width: calc(10px + 1rem); }
"#,
    );
}

#[test]
fn redundant_shorthand_values() {
    example(
        "redundant-shorthand-values",
        r#"
.a { margin: 0 0 0 0; } /* want "means the same as `0`" */
.b { padding: 4px 8px 4px 8px; } /* want "means the same as `4px 8px`" */
.c { margin: 0 auto; }
"#,
    );
    let report = run(
        &tx0_css_rules::pack_with(Dialect::CSS, Vec::new()),
        rule("redundant-shorthand-values").as_ref(),
        ".a { margin: 0 0 0 0; }",
    );
    assert_eq!(report.findings[0].fix.as_ref().unwrap().edits[0].replacement, "0");
}

#[test]
fn longhands_to_shorthand() {
    example(
        "longhands-to-shorthand",
        r#"
.a { margin-top: 0; margin-right: 1px; margin-bottom: 0; margin-left: 1px; } /* want "can be one `margin`" */
.b { margin-top: 0; margin-bottom: 0; }
"#,
    );
}

#[test]
fn uppercase_hex_color() {
    example(
        "uppercase-hex-color",
        r#"
.a { color: #FFF; } /* want "is written in uppercase" */
.b { color: #fff; }
"#,
    );
}

#[test]
fn long_hex_color() {
    example(
        "long-hex-color",
        r#"
.a { color: #ffffff; } /* want "`#fff` is the same color" */
.b { color: #fafafb; }
"#,
    );
}

#[test]
fn empty_comment() {
    example(
        "empty-comment",
        r#"
.a { color: red; } /* */ /* want "the comment is empty" */
.b { color: blue; }
"#,
    );
}

#[test]
fn todo_comment() {
    example(
        "todo-comment",
        r#"
/* TODO: dark theme */ .a { color: red; } /* want "marks unfinished work" */
.b { color: blue; }
"#,
    );
}

#[test]
fn file_length() {
    assert_eq!(count("file-length", &".a { color: red; }\n".repeat(2001)), 1);
    assert_eq!(count("file-length", &".a { color: red; }\n".repeat(2000)), 0);
}

#[test]
fn sass_import_deprecated() {
    example_in(
        Dialect::SCSS,
        "sass-import-deprecated",
        r#"
@import "variables"; // want "use `@use` or `@forward`"
@import "theme.css";
@use "mixins";
"#,
    );
}

#[test]
fn debug_directive() {
    example_in(
        Dialect::SCSS,
        "debug-directive",
        r#"
@function double($n) {
  @debug $n; // want "prints on every build"
  @return $n * 2;
}
"#,
    );
}

#[test]
fn obsolete_vendor_prefix() {
    example(
        "obsolete-vendor-prefix",
        r#"
.a { -khtml-user-select: none; user-select: none; } /* want "no current browser reads" */
.b { -webkit-user-select: none; }
"#,
    );
}

#[test]
fn transition_all() {
    example(
        "transition-all",
        r#"
.a { transition: all .2s; } /* want "animates every property" */
.b { transition: opacity .2s; }
"#,
    );
}

#[test]
fn box_model_size() {
    example(
        "box-model-size",
        r#"
.a { width: 200px; padding: 10px; } /* want "set `box-sizing: border-box`" */
.b { width: 200px; padding: 10px; box-sizing: border-box; }
"#,
    );
}

#[test]
fn zero_with_unit() {
    example(
        "zero-with-unit",
        r#"
.a { margin: 0px auto; } /* want "a zero length needs no `px`" */
.b { margin: 0 auto; transition-delay: 0s; width: calc(0px + 1rem); }
/* jenkins: `calc(100% - var(--inset))` would get `calc(100% - 0)`, which is invalid */
:root { --inset: 0px; }
.c { width: calc(100% - var(--inset)); }
/* a unitless 0 in `flex` is a flex factor: `flex: 1 0` is not `flex: 1 0px` */
.d { flex: 1 0px; -webkit-flex: 0px; flex-basis: 0px; columns: 0px 3; font: 0px/1 a; border-image-width: 0px; }
"#,
    );
}

#[test]
fn deprecated_property() {
    example(
        "deprecated-property",
        r#"
.a { page-break-before: always; } /* want "was replaced by `break-before`" */
.b { break-before: page; }
"#,
    );
}

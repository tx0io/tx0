//! The rules about conformance to the HTML standard: structure, attributes and values
//! that browsers read differently from what the markup suggests.

mod common;

use common::{count, example};

#[test]
fn duplicate_id() {
    example(
        "duplicate-id",
        r#"
<div id="main">a</div>
<div id="main">b</div> <!-- want "the id `main` is used above already" -->
<div id="other">c</div>
<template><div id="main">copied at run time</div></template>
"#,
    );
    assert_eq!(count("duplicate-id", "{% if a %}<p id=x>{% else %}<p id=x>{% endif %}"), 0);
}

#[test]
fn duplicate_attribute() {
    example(
        "duplicate-attribute",
        r#"
<div class="a" id="x" class="b">x</div> <!-- want "`class` is set above already" -->
<div class="a" id="y">y</div>
"#,
    );
}

#[test]
fn unclosed_element() {
    example(
        "unclosed-element",
        r#"<!DOCTYPE html>
<html lang="en">
<body>
<div class="card"> <!-- want "the `div` has no end tag" -->
  <p>text
  <ul><li>one<li>two</ul>
</body>
</html>
"#,
    );
    assert_eq!(count("unclosed-element", "<div class=\"wrapper\">\n<p>a part of a page"), 0);
}

#[test]
fn stray_end_tag() {
    example(
        "stray-end-tag",
        r#"<!DOCTYPE html>
<html lang="en"><body>
<p>One <div>block</div></p> <!-- want "`</p>` closes no open element" -->
<br></br> <!-- want "a void element" -->
</body></html>
"#,
    );
}

#[test]
fn self_closing_non_void() {
    example(
        "self-closing-non-void",
        r#"
<div class="spacer"/> <!-- want "does not close the element" -->
<br/>
<svg viewBox="0 0 1 1"><path d="M0 0"/></svg>
<my-icon/>
</div>
"#,
    );
    // Thymeleaf writes these with an end tag.
    let template = "<table xmlns:th=\"http://www.thymeleaf.org\"><tr><td th:text=\"${owner.city}\"/><td th:replace=\"~{x :: y}\"/></tr></table>\n";
    assert_eq!(count("self-closing-non-void", template), 0);
}

#[test]
fn missing_attribute_space() {
    example(
        "missing-attribute-space",
        r#"
<a href="/x"class="y">x</a> <!-- want "without a space" -->
<a href="/x" class="y">x</a>
"#,
    );
}

#[test]
fn malformed_attribute_name() {
    example(
        "malformed-attribute-name",
        r#"
<div class="a"">x</div> <!-- want "is not an attribute name" -->
<div class="a">x</div>
"#,
    );
}

#[test]
fn quote_in_unquoted_value() {
    example(
        "quote-in-unquoted-value",
        r#"
<a href=page"x>x</a> <!-- want "holds a quote" -->
<a href=page.html>x</a>
"#,
    );
}

#[test]
fn missing_doctype() {
    example(
        "missing-doctype",
        r#"<html lang="en"> <!-- want "renders in quirks mode" -->
<head><title>t</title></head>
</html>
"#,
    );
    assert_eq!(count("missing-doctype", "<!doctype html>\n<html lang=en></html>"), 0);
}

#[test]
fn legacy_doctype() {
    example(
        "legacy-doctype",
        r#"<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0 Strict//EN" "http://www.w3.org/TR/xhtml1/DTD/xhtml1-strict.dtd"> <!-- want "an old HTML version" -->
<html lang="en"></html>
"#,
    );
    assert_eq!(count("legacy-doctype", "<!DOCTYPE html>\n<html></html>"), 0);
}

#[test]
fn late_charset() {
    let filler = "<!-- filler -->\n".repeat(80);
    example(
        "late-charset",
        &format!(
            "<html><head>\n{filler}<meta charset=\"utf-8\"> <!-- want \"after the first 1024 bytes\" -->\n</head></html>\n"
        ),
    );
    assert_eq!(count("late-charset", "<html><head><meta charset=\"utf-8\"></head></html>"), 0);
}

#[test]
fn legacy_charset() {
    example(
        "legacy-charset",
        r#"
<meta charset="iso-8859-1"> <!-- want "declared as `iso-8859-1`" -->
<meta http-equiv="Content-Type" content="text/html; charset=windows-1252"> <!-- want "declared as `windows-1252`" -->
<meta charset="UTF-8">
"#,
    );
}

#[test]
fn repeated_head_element() {
    example(
        "repeated-head-element",
        r#"<!DOCTYPE html>
<html lang="en"><head>
<meta charset="utf-8">
<title>One</title>
<title>Two</title> <!-- want "has a `title` already" -->
<meta charset="utf-8"> <!-- want "has an encoding declaration already" -->
</head><body><svg><title>icon</title></svg></body></html>
"#,
    );
}

#[test]
fn base_after_urls() {
    example(
        "base-after-urls",
        r#"
<link rel="stylesheet" href="site.css">
<base href="/docs/"> <!-- want "resolve their URLs without this base" -->
"#,
    );
    assert_eq!(count("base-after-urls", "<base href=\"/\"><link rel=stylesheet href=a.css>"), 0);
}

#[test]
fn head_element_in_body() {
    example(
        "head-element-in-body",
        r#"<html><head></head><body>
<title>Late</title> <!-- want "a `title` in the body is ignored" -->
<meta itemprop="name" content="x">
<svg><title>icon</title></svg>
</body></html>
"#,
    );
}

#[test]
fn several_selected_options() {
    example(
        "several-selected-options",
        r#"
<select name="size">
  <option selected>S</option>
  <option selected>M</option> <!-- want "another option is selected already" -->
</select>
<select name="tags" multiple><option selected>a</option><option selected>b</option></select>
"#,
    );
}

#[test]
fn unknown_input_type() {
    example(
        "unknown-input-type",
        r#"
<input type="integer" name="n"> <!-- want "does not exist and shows a text field" -->
<input type="datetime" name="d"> <!-- want "replaced by `datetime-local`" -->
<input type="number" name="n">
"#,
    );
}

#[test]
fn unknown_button_type() {
    example(
        "unknown-button-type",
        r#"
<button type="cancel">Cancel</button> <!-- want "the button submits the form" -->
<button type="button">Cancel</button>
"#,
    );
}

#[test]
fn nested_form() {
    example(
        "nested-form",
        r#"
<form action="/a">
  <form action="/b"></form> <!-- want "a form inside a form is dropped" -->
</form>
"#,
    );
}

#[test]
fn empty_url() {
    example(
        "empty-url",
        r#"
<img src="" alt="x"> <!-- want "load the page itself" -->
<script src=""></script> <!-- want "load the page itself" -->
<img src="a.png" alt="x">
<a href="">here</a>
"#,
    );
}

#[test]
fn usemap_without_hash() {
    example(
        "usemap-without-hash",
        r##"
<img src="m.png" alt="Map" usemap="nav"> <!-- want "needs a `#`" -->
<img src="m.png" alt="Map" usemap="#nav">
"##,
    );
}

#[test]
fn false_boolean_attribute() {
    example(
        "false-boolean-attribute",
        r#"
<input name="a" disabled="false"> <!-- want "still turns `disabled` on" -->
<input name="b" disabled>
<input name="c" [disabled]="false">
<my-toggle checked="false"></my-toggle>
"#,
    );
}

#[test]
fn script_src_with_content() {
    example(
        "script-src-with-content",
        r#"
<script src="app.js">init();</script> <!-- want "never runs" -->
<script src="app.js"></script>
<script>init();</script>
"#,
    );
}

#[test]
fn defer_without_src() {
    example(
        "defer-without-src",
        r#"
<script defer>init();</script> <!-- want "`defer` has no effect" -->
<script defer src="app.js"></script>
<script type="module" async>import "./a.js";</script>
"#,
    );
}

#[test]
fn srcset_without_sizes() {
    example(
        "srcset-without-sizes",
        r#"
<img src="a.jpg" srcset="a-400.jpg 400w, a-800.jpg 800w" alt="A"> <!-- want "there is no `sizes`" -->
<img src="a.jpg" srcset="a-400.jpg 400w, a-800.jpg 800w" sizes="50vw" alt="A">
<img src="a.jpg" srcset="a.jpg 1x, a@2x.jpg 2x" alt="A">
"#,
    );
}

#[test]
fn mixed_srcset_descriptors() {
    example(
        "mixed-srcset-descriptors",
        r#"
<img src="a.jpg" srcset="a-400.jpg 400w, a@2x.jpg 2x" sizes="50vw" alt="A"> <!-- want "mixes width and density" -->
<img src="a.jpg" srcset="a.jpg 1x, a@2x.jpg 2x" alt="A">
"#,
    );
}

#[test]
fn meta_without_content() {
    example(
        "meta-without-content",
        r#"
<meta name="description"> <!-- want "has no `content`" -->
<meta name="description" content="A page">
<meta charset="utf-8">
"#,
    );
}

#[test]
fn input_attribute_without_effect() {
    example(
        "input-attribute-without-effect",
        r#"
<input type="checkbox" placeholder="Agree"> <!-- want "`placeholder` has no effect on an input of type `checkbox`" -->
<input type="number" maxlength="4"> <!-- want "`maxlength` has no effect" -->
<input type="hidden" name="t" required> <!-- want "`required` has no effect" -->
<input type="text" maxlength="40" placeholder="Name">
<input placeholder="Search">
"#,
    );
}

#[test]
fn invalid_character_reference() {
    example(
        "invalid-character-reference",
        r#"
<p>Broken &#xD800; character</p> <!-- want "cannot appear in a document" -->
<p title="&#0;">x</p> <!-- want "cannot appear in a document" -->
<p>Fine &#x263A; and &#169;</p>
"#,
    );
}

#[test]
fn nested_comment() {
    example(
        "nested-comment",
        r#"
<!-- outer <!-- inner --> <!-- want "comments do not nest" -->
<!--[if IE]><p>old</p><![endif]-->
<p>x</p>
"#,
    );
}

#[test]
fn invalid_id() {
    example(
        "invalid-id",
        r#"
<div id="">x</div> <!-- want "the `id` is empty" -->
<div id="main content">y</div> <!-- want "holds whitespace" -->
<div id="main">z</div>
"#,
    );
}

#[test]
fn unknown_element() {
    example(
        "unknown-element",
        r#"
<tabel><tr><td>x</td></tr></tabel> <!-- want "`<tabel>` is not an HTML element" -->
<my-element></my-element>
<svg><feGaussianBlur/></svg>
<section>ok</section>
"#,
    );
}

#[test]
fn misspelled_attribute() {
    example(
        "misspelled-attribute",
        r#"
<a herf="/about">About</a> <!-- want "`href` was probably meant" -->
<img scr="a.png" alt="A"> <!-- want "`src` was probably meant" -->
<div clas="x">y</div> <!-- want "`class` was probably meant" -->
<a href="/" rel="me">ok</a>
<div data-x="1" ng-if="a">z</div>
"#,
    );
}

#[test]
fn dimension_with_unit() {
    example(
        "dimension-with-unit",
        r#"
<img src="a.png" alt="A" width="100px"> <!-- want "is a number of pixels" -->
<img src="a.png" alt="A" height="50%"> <!-- want "is a number of pixels" -->
<img src="a.png" alt="A" width="100" height="80">
"#,
    );
}

#[test]
fn duplicate_class() {
    example(
        "duplicate-class",
        r#"
<div class="card shadow card">x</div> <!-- want "the class `card` is listed twice" -->
<div class="card shadow">y</div>
"#,
    );
}

#[test]
fn label_several_controls() {
    example(
        "label-several-controls",
        r#"
<label>Date <input name="d"> <input name="m"></label> <!-- want "wraps 2 form controls" -->
<label>Name <input name="n"></label>
"#,
    );
}

#[test]
fn main_inside_section() {
    example(
        "main-inside-section",
        r#"
<article>
  <main>content</main> <!-- want "cannot be inside a `article`" -->
</article>
<main>fine</main>
"#,
    );
}

#[test]
fn end_tag_with_attributes() {
    example(
        "end-tag-with-attributes",
        r#"
<div>x</div class="a"> <!-- want "end tags take no attributes" -->
<div>y</div>
"#,
    );
}

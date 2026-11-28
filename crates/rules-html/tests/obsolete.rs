//! The rules about obsolete features and the strict rules about search engines,
//! performance and style.

mod common;

use common::{count, example, rule};
use tx0_rule::testing::run;

#[test]
fn obsolete_element() {
    example(
        "obsolete-element",
        r#"
<center>Welcome</center> <!-- want "`<center>` is obsolete; use CSS" -->
<font color="red">Sale</font> <!-- want "`<font>` is obsolete" -->
<marquee>News</marquee> <!-- want "`<marquee>` is obsolete" -->
<del>old price</del>
<svg><font></font></svg>
"#,
    );
}

#[test]
fn presentational_attribute() {
    example(
        "presentational-attribute",
        r##"
<table cellpadding="4"> <!-- want "`cellpadding` on a `table` is obsolete" -->
  <tr><td valign="top">x</td></tr> <!-- want "`valign` on a `td` is obsolete" -->
</table>
<img src="a.png" alt="A" width="10">
<body bgcolor="#fff"></body> <!-- want "`bgcolor` on a `body` is obsolete" -->
"##,
    );
}

#[test]
fn obsolete_attribute() {
    example(
        "obsolete-attribute",
        r#"
<script language="javascript" src="a.js"></script> <!-- want "`language` on a `script` is obsolete" -->
<table summary="Totals"><tr><td>1</td></tr></table> <!-- want "`summary` on a `table` is obsolete" -->
<html manifest="app.appcache"></html> <!-- want "application caches were removed" -->
<label for="x">X</label>
"#,
    );
}

#[test]
fn anchor_name() {
    example(
        "anchor-name",
        r##"
<a name="top"></a> <!-- want "put an `id` on the target element" -->
<a href="#top" id="back">Back</a>
"##,
    );
}

#[test]
fn redundant_script_type() {
    example(
        "redundant-script-type",
        r#"
<script type="text/javascript" src="a.js"></script> <!-- want "JavaScript is the default" -->
<script type="module" src="b.js"></script>
"#,
    );
    let report = run(
        &tx0_html_rules::pack_with(Vec::new()),
        rule("redundant-script-type").as_ref(),
        "<script type=\"text/javascript\" src=\"a.js\"></script>",
    );
    let fix = report.findings[0].fix.as_ref().expect("a fix");
    let mut fixed = "<script type=\"text/javascript\" src=\"a.js\"></script>".to_owned();
    let span = fix.edits[0].span;
    fixed.replace_range(span.start as usize..span.end as usize, &fix.edits[0].replacement);
    assert_eq!(fixed, "<script src=\"a.js\"></script>");
}

#[test]
fn redundant_style_type() {
    example(
        "redundant-style-type",
        r#"
<style type="text/css">p { color: red; }</style> <!-- want "CSS is the default" -->
<link rel="stylesheet" type="text/css" href="a.css"> <!-- want "CSS is the default" -->
<style>p { color: blue; }</style>
"#,
    );
}

#[test]
fn legacy_content_type_meta() {
    example(
        "legacy-content-type-meta",
        r#"
<meta http-equiv="Content-Type" content="text/html; charset=utf-8"> <!-- want "declares the encoding more simply" -->
<meta charset="utf-8">
"#,
    );
}

#[test]
fn compatibility_mode_meta() {
    example(
        "compatibility-mode-meta",
        r#"
<meta http-equiv="X-UA-Compatible" content="IE=edge"> <!-- want "only to Internet Explorer" -->
"#,
    );
}

#[test]
fn conditional_comment() {
    example(
        "conditional-comment",
        r#"
<!--[if lt IE 9]><script src="html5shiv.js"></script><![endif]--> <!-- want "read only by old Internet Explorer" -->
<!-- a plain comment -->
<p>x</p>
"#,
    );
}

#[test]
fn page_without_description() {
    example(
        "page-without-description",
        r#"<!DOCTYPE html>
<html lang="en">
<head><title>Home</title></head> <!-- want "has no `<meta name=" -->
</html>
"#,
    );
}

#[test]
fn long_title() {
    example(
        "long-title",
        r#"<!DOCTYPE html>
<html lang="en">
<head><title>A very long page title that goes on and on well past what any search engine shows</title></head> <!-- want "search results show about 60" -->
</html>
"#,
    );
}

#[test]
fn image_without_dimensions() {
    example(
        "image-without-dimensions",
        r#"
<img src="hero.jpg" alt="Hero"> <!-- want "has no `width` and `height`" -->
<img src="hero.jpg" alt="Hero" width="1200" height="600">
"#,
    );
}

#[test]
fn several_top_headings() {
    example(
        "several-top-headings",
        r#"<!DOCTYPE html>
<html lang="en"><body>
<h1>Shop</h1>
<h1>Offers</h1> <!-- want "has an `h1` already" -->
</body></html>
"#,
    );
}

#[test]
fn page_without_viewport() {
    example(
        "page-without-viewport",
        r#"<!DOCTYPE html>
<html lang="en">
<head><title>Home</title></head> <!-- want "renders at desktop width" -->
</html>
"#,
    );
}

#[test]
fn blocking_head_script() {
    example(
        "blocking-head-script",
        r#"<html><head>
<script src="analytics.js"></script> <!-- want "blocks rendering" -->
<script src="app.js" defer></script>
<script type="module" src="m.js"></script>
</head><body><script src="late.js"></script></body></html>
"#,
    );
}

#[test]
fn inline_style_attribute() {
    example(
        "inline-style-attribute",
        r#"
<p style="color: red">Sale</p> <!-- want "styled inline" -->
<p class="sale">Sale</p>
"#,
    );
}

#[test]
fn todo_comment() {
    example(
        "todo-comment",
        r#"
<!-- TODO: add the footer links --> <!-- want "marks unfinished work" -->
<!-- the footer -->
<p>x</p>
"#,
    );
}

#[test]
fn nesting_depth() {
    let deep = format!("{}x{}", "<div>".repeat(33), "</div>".repeat(33));
    assert_eq!(count("nesting-depth", &deep), 1);
    let shallow = format!("{}x{}", "<div>".repeat(32), "</div>".repeat(32));
    assert_eq!(count("nesting-depth", &shallow), 0);
}

#[test]
fn file_length() {
    let long = "<p>x</p>\n".repeat(2001);
    assert_eq!(count("file-length", &long), 1);
    assert_eq!(count("file-length", &"<p>x</p>\n".repeat(2000)), 0);
}

#[test]
fn uppercase_tag_name() {
    example(
        "uppercase-tag-name",
        r#"
<DIV>x</DIV> <!-- want "is written in uppercase" -->
<div>y</div>
<svg><foreignObject></foreignObject></svg>
"#,
    );
}

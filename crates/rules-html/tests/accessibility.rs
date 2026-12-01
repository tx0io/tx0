//! The rules about accessibility.

mod common;

use common::{count, example};

#[test]
fn img_without_alt() {
    example(
        "img-without-alt",
        r#"
<img src="logo.png"> <!-- want "has no `alt` text" -->
<img src="rule.png" alt="">
<img src="chart.png" alt="Sales by month">
<img src="icon.png" aria-label="Settings">
<img [alt]="caption" src="x.png">
<img :alt="caption" src="x.png">
<img src="x.png" {{ attrs }}>
"#,
    );
}

#[test]
fn uninformative_alt() {
    example(
        "uninformative-alt",
        r#"
<img src="a.png" alt="banner.png"> <!-- want "is a file name" -->
<img src="b.png" alt="Image"> <!-- want "says nothing about the image" -->
<img src="c.png" alt="Two people at a desk">
<area href="/" alt="spacer"> <!-- want "says nothing" -->
"#,
    );
}

#[test]
fn alt_says_image() {
    example(
        "alt-says-image",
        r#"
<img src="a.png" alt="Image of a lighthouse"> <!-- want "says it is an image" -->
<img src="b.png" alt="A lighthouse at dusk">
"#,
    );
}

#[test]
fn area_without_alt() {
    example(
        "area-without-alt",
        r#"
<map name="m">
  <area shape="rect" coords="0,0,10,10" href="/a"> <!-- want "no `alt` text" -->
  <area shape="rect" coords="10,0,20,10" href="/b" alt="Beta">
  <area shape="rect" coords="20,0,30,10">
</map>
"#,
    );
}

#[test]
fn image_button_without_alt() {
    example(
        "image-button-without-alt",
        r#"
<input type="image" src="go.png"> <!-- want "no `alt` text" -->
<input type="image" src="go.png" alt="Search">
<input type="text">
"#,
    );
}

#[test]
fn object_without_alternative() {
    example(
        "object-without-alternative",
        r#"
<object data="movie.mp4"></object> <!-- want "no fallback content" -->
<object data="movie.mp4"><param name="a" value="b"></object> <!-- want "no fallback content" -->
<object data="chart.svg">A chart of sales.</object>
<object data="chart.svg" title="Sales chart"></object>
"#,
    );
}

#[test]
fn svg_image_without_name() {
    example(
        "svg-image-without-name",
        r#"
<svg role="img" viewBox="0 0 1 1"><path d="M0 0"/></svg> <!-- want "no `title` child" -->
<svg role="img" viewBox="0 0 1 1"><title>Logo</title></svg>
<svg role="img" aria-label="Logo"></svg>
<svg viewBox="0 0 1 1"></svg>
"#,
    );
}

#[test]
fn frame_without_title() {
    example(
        "frame-without-title",
        r#"
<iframe src="/map"></iframe> <!-- want "has no `title`" -->
<iframe src="/map" title="Map of the area"></iframe>
<iframe src="/tag" height="0" width="0" style="display:none"></iframe>
<iframe src="/x" hidden></iframe>
"#,
    );
}

#[test]
fn html_without_lang() {
    example(
        "html-without-lang",
        r#"<!DOCTYPE html>
<html> <!-- want "no `lang` attribute" -->
<head><title>t</title></head>
</html>
"#,
    );
    assert_eq!(count("html-without-lang", "<!DOCTYPE html><html lang=\"de\"></html>"), 0);
    assert_eq!(count("html-without-lang", "<html lang=\"{{ site.lang }}\"></html>"), 0);
    // Thymeleaf: a page that takes its `html` from a layout, and a file of fragments.
    let page = "<!DOCTYPE html>\n<html xmlns:th=\"http://www.thymeleaf.org\" th:replace=\"~{fragments/layout :: layout (~{::body},'owners')}\">\n<body></body></html>\n";
    assert_eq!(count("html-without-lang", page), 0);
    let fragments = "<!DOCTYPE html>\n<html xmlns:th=\"http://www.thymeleaf.org\">\n<body><div th:fragment=\"input (label, name)\"></div></body></html>\n";
    assert_eq!(count("html-without-lang", fragments), 0);
    let layout = "<!DOCTYPE html>\n<html xmlns:th=\"http://www.thymeleaf.org\" th:fragment=\"layout (template, menu)\">\n<body></body></html>\n";
    assert_eq!(count("html-without-lang", layout), 1);
}

#[test]
fn invalid_language_tag() {
    example(
        "invalid-language-tag",
        r#"
<p lang="en_US">Color</p> <!-- want "is not a language tag" -->
<p lang="english">Hello</p> <!-- want "is not a language tag" -->
<p lang="pt-BR">Olá</p>
<p lang="zh-Hant-TW">你好</p>
<p lang="">unknown</p>
<link rel="alternate" hreflang="x-default" href="/">
"#,
    );
}

#[test]
fn page_without_title() {
    example(
        "page-without-title",
        r#"<!DOCTYPE html>
<html lang="en"> <!-- want "has no `title` element" -->
<head><meta charset="utf-8"></head>
<body><svg><title>icon</title></svg></body>
</html>
"#,
    );
    assert_eq!(count("page-without-title", "<head><meta charset=utf-8></head><p>a part</p>"), 0);
}

#[test]
fn empty_page_title() {
    example(
        "empty-page-title",
        r#"<!DOCTYPE html>
<html lang="en">
<head><title> </title></head> <!-- want "title is empty" -->
</html>
"#,
    );
    assert_eq!(count("empty-page-title", "<html><head><title>Home</title></head></html>"), 0);
}

#[test]
fn heading_level_skipped() {
    example(
        "heading-level-skipped",
        r#"
<h1>Guide</h1>
<h2>Install</h2>
<h4>On Linux</h4> <!-- want "an `h4` follows an `h2`" -->
<h3>On Windows</h3>
<h2>Use</h2>
"#,
    );
}

#[test]
fn empty_heading() {
    example(
        "empty-heading",
        r#"
<h2></h2> <!-- want "heading is empty" -->
<h3><img src="logo.png" alt=""></h3> <!-- want "heading is empty" -->
<h2><img src="logo.png" alt="Acme"></h2>
<h3>Prices</h3>
<h4 aria-hidden="true"></h4>
"#,
    );
}

#[test]
fn control_without_label() {
    example(
        "control-without-label",
        r#"<!DOCTYPE html>
<html lang="en"><body>
<form>
  <input type="text" name="q"> <!-- want "the text field has no label" -->
  <label for="email">Email</label> <input type="email" id="email">
  <label>Name <input name="name"></label>
  <input type="search" aria-label="Search">
  <input type="hidden" name="token" value="x">
  <input type="submit" value="Send">
  <select name="size"><option>S</option></select> <!-- want "the select field has no label" -->
  <textarea placeholder="Your message"></textarea>
  <input th:replace="~{fragments/inputField :: input ('Name', 'name', 'text')}" type="text">
</form>
</body></html>
"#,
    );
}

#[test]
fn label_target_missing() {
    example(
        "label-target-missing",
        r#"<!DOCTYPE html>
<html lang="en"><body>
<label for="mail">Email</label> <!-- want "no element has the id `mail`" -->
<input id="email" type="email">
<label for="email">Email</label>
</body></html>
"#,
    );
}

#[test]
fn label_target_not_labelable() {
    example(
        "label-target-not-labelable",
        r#"
<label for="box">Options</label> <!-- want "points at a `div`" -->
<div id="box"></div>
<label for="age">Age</label>
<input id="age" type="number">
"#,
    );
}

#[test]
fn button_without_name() {
    example(
        "button-without-name",
        r#"
<button type="button"><svg viewBox="0 0 1 1"><path d="M0 0"/></svg></button> <!-- want "no text and no `aria-label`" -->
<button type="button" aria-label="Close"><svg viewBox="0 0 1 1"></svg></button>
<button type="submit">Send</button>
<button type="button"><img src="x.png" alt="Delete"></button>
<input type="button"> <!-- want "no text" -->
<input type="button" value="Go">
"#,
    );
}

#[test]
fn link_without_name() {
    example(
        "link-without-name",
        r#"
<a href="/cart"><i class="icon-cart"></i></a> <!-- want "no text and no `aria-label`" -->
<a href="/cart" aria-label="Cart"><i class="icon-cart"></i></a>
<a href="/home"><img src="logo.png" alt="Home"></a>
<a name="top"></a>
<a href="/about">About</a>
"#,
    );
}

#[test]
fn vague_link_text() {
    example(
        "vague-link-text",
        r#"
<p>The report is ready. <a href="/report.pdf">Click here</a>.</p> <!-- want "does not say where" -->
<a href="/report.pdf">Download the annual report</a>
<a href="/x">Read more...</a> <!-- want "does not say where" -->
"#,
    );
}

#[test]
fn positive_tabindex() {
    example(
        "positive-tabindex",
        r#"
<input tabindex="3"> <!-- want "out of the page order" -->
<div tabindex="0">focusable</div>
<div tabindex="-1">programmatic</div>
"#,
    );
}

#[test]
fn duplicate_accesskey() {
    example(
        "duplicate-accesskey",
        r#"
<a href="/" accesskey="h">Home</a>
<a href="/help" accesskey="H">Help</a> <!-- want "access key `h` is used above" -->
<a href="/search" accesskey="s">Search</a>
"#,
    );
}

#[test]
fn hidden_focusable() {
    example(
        "hidden-focusable",
        r#"
<a href="/skip" aria-hidden="true">Skip</a> <!-- want "can still take focus" -->
<button aria-hidden="true" tabindex="-1">x</button>
<span aria-hidden="true">★</span>
"#,
    );
}

#[test]
fn hidden_body() {
    example(
        "hidden-body",
        r#"<html><body aria-hidden="true"> <!-- want "hides the whole page" -->
</body></html>
"#,
    );
}

#[test]
fn unknown_aria_attribute() {
    example(
        "unknown-aria-attribute",
        r#"
<div role="dialog" aria-labeledby="t"> <!-- want "the attribute is `aria-labelledby`" -->
<h2 id="t">Title</h2>
<span aria-describedby="t">x</span>
<span aria-foo="1">y</span> <!-- want "`aria-foo` is not an ARIA attribute" -->
</div>
"#,
    );
}

#[test]
fn unknown_role() {
    example(
        "unknown-role",
        r#"
<div role="buton">Save</div> <!-- want "`buton` is not an ARIA role" -->
<div role="button">Save</div>
<div role="switch checkbox">Dark</div>
<div role="doc-chapter">One</div>
"#,
    );
}

#[test]
fn abstract_role() {
    example(
        "abstract-role",
        r#"
<div role="widget">x</div> <!-- want "`widget` is an abstract role" -->
<div role="region" aria-label="News">y</div>
"#,
    );
}

#[test]
fn invalid_aria_value() {
    example(
        "invalid-aria-value",
        r#"
<div aria-hidden="yes">x</div> <!-- want "takes `true`, `false`, `undefined`, not `yes`" -->
<div aria-live="loud">y</div> <!-- want "not `loud`" -->
<div aria-live="polite">z</div>
<div aria-checked="MIXED" role="checkbox">w</div>
"#,
    );
}

#[test]
fn aria_reference_missing() {
    example(
        "aria-reference-missing",
        r#"<!DOCTYPE html>
<html lang="en"><body>
<div role="dialog" aria-labelledby="title">  <!-- want "no element has the id `title`" -->
<h2 id="heading">Settings</h2>
<input aria-describedby="heading hint"> <!-- want "no element has the id `hint`" -->
<button aria-controls="heading">Toggle</button>
</div>
</body></html>
"#,
    );
}

#[test]
fn redundant_role() {
    example(
        "redundant-role",
        r#"
<button role="button">Save</button> <!-- want "has the role `button` already" -->
<nav role="navigation"></nav> <!-- want "has the role `navigation` already" -->
<ul role="list"><li>a</li></ul>
<div role="button">x</div>
"#,
    );
}

#[test]
fn presentation_on_focusable() {
    example(
        "presentation-on-focusable",
        r#"
<a href="/x" role="presentation">x</a> <!-- want "is ignored on a focusable `a`" -->
<img src="a.png" alt="" role="presentation">
<table role="none"><tr><td>layout</td></tr></table>
"#,
    );
}

#[test]
fn role_missing_state() {
    example(
        "role-missing-state",
        r#"
<div role="checkbox" tabindex="0">Remember me</div> <!-- want "needs `aria-checked`" -->
<div role="checkbox" aria-checked="false" tabindex="0">Remember me</div>
<input type="checkbox" role="switch">
<div role="slider" tabindex="0"></div> <!-- want "needs `aria-valuenow`" -->
<h2 role="heading">x</h2>
"#,
    );
}

#[test]
fn headers_reference_missing() {
    example(
        "headers-reference-missing",
        r#"<!DOCTYPE html>
<html lang="en"><body>
<table>
  <tr><th id="name">Name</th><th id="qty">Count</th></tr>
  <tr><td headers="name">Apples</td><td headers="count">3</td></tr> <!-- want "no element has the id `count`" -->
</table>
</body></html>
"#,
    );
}

#[test]
fn viewport_blocks_zoom() {
    example(
        "viewport-blocks-zoom",
        r#"
<meta name="viewport" content="width=device-width, user-scalable=no"> <!-- want "`user-scalable=no`" -->
<meta name="viewport" content="width=device-width, maximum-scale=1.0"> <!-- want "`maximum-scale=1.0`" -->
<meta name="viewport" content="width=device-width, initial-scale=1">
"#,
    );
}

#[test]
fn timed_refresh() {
    example(
        "timed-refresh",
        r#"
<meta http-equiv="refresh" content="30"> <!-- want "after 30 seconds" -->
<meta http-equiv="refresh" content="5; url=/new"> <!-- want "after 5 seconds" -->
<meta http-equiv="refresh" content="0; url=/moved">
"#,
    );
}

#[test]
fn autoplay_with_sound() {
    example(
        "autoplay-with-sound",
        r#"
<video src="intro.mp4" autoplay></video> <!-- want "plays with sound" -->
<video src="loop.mp4" autoplay muted loop playsinline></video>
<audio src="a.mp3" controls></audio>
"#,
    );
}

#[test]
fn video_without_captions() {
    example(
        "video-without-captions",
        r#"
<video src="talk.mp4" controls></video> <!-- want "no `track`" -->
<video src="talk.mp4" controls><track kind="captions" src="talk.vtt" srclang="en"></video>
<video src="bg.mp4" autoplay muted loop></video>
"#,
    );
}

#[test]
fn fieldset_without_legend() {
    example(
        "fieldset-without-legend",
        r#"
<fieldset><input type="radio" name="a"></fieldset> <!-- want "has no `legend`" -->
<fieldset><legend>Size</legend><input type="radio" name="b"></fieldset>
"#,
    );
}

#[test]
fn invalid_autocomplete() {
    example(
        "invalid-autocomplete",
        r#"
<input name="email" autocomplete="nope"> <!-- want "`nope` is not an autofill token" -->
<input name="email" autocomplete="email">
<input name="pw" type="password" autocomplete="new-password">
<input name="tel" autocomplete="shipping tel">
<input name="x" autocomplete="off">
<form autocomplete="false"></form> <!-- want "`false` is not an autofill token" -->
"#,
    );
}

#[test]
fn invalid_header_scope() {
    example(
        "invalid-header-scope",
        r#"
<table><tr><th scope="column">A</th><th scope="col">B</th></tr></table> <!-- want "is not one of `row`" -->
"#,
    );
}

#[test]
fn several_main_landmarks() {
    example(
        "several-main-landmarks",
        r#"<!DOCTYPE html>
<html lang="en"><body>
<main>first</main>
<main>second</main> <!-- want "has a visible `main` element already" -->
<main hidden>third</main>
</body></html>
"#,
    );
}

#[test]
fn page_without_main() {
    example(
        "page-without-main",
        r#"<!DOCTYPE html>
<html lang="en">
<body> <!-- want "has no `main` element" -->
<div>content</div>
</body></html>
"#,
    );
    assert_eq!(count("page-without-main", "<html><body><div role=\"main\">x</div></body></html>"), 0);
}

#[test]
fn nested_interactive() {
    example(
        "nested-interactive",
        r#"
<a href="/item">
  <button type="button">Add</button> <!-- want "a `button` inside a `a`" -->
</a>
<button type="button"><a href="/x">x</a></button> <!-- want "a `a` inside a `button`" -->
<a href="/y"><span>plain</span></a>
"#,
    );
}

#[test]
fn click_without_keyboard() {
    example(
        "click-without-keyboard",
        r#"
<div onclick="open()">Open</div> <!-- want "reacts to clicks but not to the keyboard" -->
<div onclick="open()" role="button" tabindex="0" onkeydown="key(event)">Open</div>
<span (click)="toggle()">More</span> <!-- want "reacts to clicks" -->
<button onclick="go()">Go</button>
"#,
    );
}

#[test]
fn hover_without_focus() {
    example(
        "hover-without-focus",
        r#"
<a href="/" onmouseover="show()">Menu</a> <!-- want "`onmouseover` has no `onfocus`" -->
<a href="/" onmouseover="show()" onfocus="show()">Menu</a>
"#,
    );
}

#[test]
fn invalid_direction() {
    example(
        "invalid-direction",
        r#"
<p dir="right">text</p> <!-- want "is not `ltr`, `rtl` or `auto`" -->
<p dir="rtl">text</p>
"#,
    );
}

#[test]
fn empty_aria_label() {
    example(
        "empty-aria-label",
        r#"
<button aria-label="">x</button> <!-- want "`aria-label` is empty" -->
<button aria-label="Close">x</button>
"#,
    );
}

#[test]
fn details_without_summary() {
    example(
        "details-without-summary",
        r#"
<details><p>More text</p></details> <!-- want "does not start with a `summary`" -->
<details><summary>Shipping</summary><p>Two days</p></details>
"#,
    );
}

#[test]
fn list_item_outside_list() {
    example(
        "list-item-outside-list",
        r#"
<div>
  <li>stray</li> <!-- want "inside a `div`, not a list" -->
</div>
<ul><li>fine</li></ul>
<div role="list"><li>also fine</li></div>
"#,
    );
}

#[test]
fn term_outside_description_list() {
    example(
        "term-outside-description-list",
        r#"
<section><p><dt>Term</dt></p></section> <!-- want "inside a `section`, not a `dl`" -->
<dl><div><dt>A</dt><dd>B</dd></div></dl>
"#,
    );
}

#[test]
fn list_child_not_item() {
    example(
        "list-child-not-item",
        r#"
<ul>
  <li>One</li>
  <div>Two</div> <!-- want "is not a list item" -->
  <template><li>t</li></template>
</ul>
"#,
    );
}

#[test]
fn table_without_headers() {
    example(
        "table-without-headers",
        r#"
<table> <!-- want "no `th` header cells" -->
  <tr><td>Apples</td><td>3</td></tr>
  <tr><td>Pears</td><td>5</td></tr>
</table>
<table>
  <tr><th>Fruit</th><th>Count</th></tr>
  <tr><td>Apples</td><td>3</td></tr>
  <tr><td>Pears</td><td>5</td></tr>
</table>
"#,
    );
}

#[test]
fn placeholder_as_label() {
    example(
        "placeholder-as-label",
        r#"<!DOCTYPE html>
<html lang="en"><body>
<input type="email" placeholder="Email"> <!-- want "named only by its placeholder" -->
<label>Name <input placeholder="Jane"></label>
</body></html>
"#,
    );
}

#[test]
fn label_on_generic() {
    example(
        "label-on-generic",
        r#"
<div aria-label="Card">x</div> <!-- want "`aria-label` on a `div` without a role" -->
<div role="region" aria-label="Card">y</div>
"#,
    );
}

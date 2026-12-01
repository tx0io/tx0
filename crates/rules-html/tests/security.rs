//! The rules about security, inline scripts included.

mod common;

use common::{count, example, rule};
use tx0_rule::testing::run;

#[test]
fn blank_target_opener() {
    example(
        "blank-target-opener",
        r#"
<a href="https://example.org/" target="_blank">Partner</a> <!-- want "add `rel=" -->
<a href="https://example.org/" target="_blank" rel="noopener">Partner</a>
<a href="https://example.org/" target="_blank" rel="noreferrer nofollow">Partner</a>
<a href="/local" target="_blank">Local</a>
<a href="https://example.org/" target="_self">Same tab</a>
"#,
    );
    let report = run(
        &tx0_html_rules::pack_with(Vec::new()),
        rule("blank-target-opener").as_ref(),
        "<a href=\"https://x.org\" target=\"_blank\">x</a>",
    );
    let fix = report.findings[0].fix.as_ref().expect("a fix");
    assert_eq!(fix.edits[0].replacement, " rel=\"noopener\"");
}

#[test]
fn inline_event_handler() {
    example(
        "inline-event-handler",
        r#"
<button onclick="save()">Save</button> <!-- want "`onclick` holds inline script" -->
<button type="button" data-action="save">Save</button>
<my-widget onchange="x()"></my-widget>
"#,
    );
}

#[test]
fn javascript_url() {
    example(
        "javascript-url",
        r#"
<a href="javascript:void(0)">Menu</a> <!-- want "`href` runs script" -->
<a href=" JavaScript:open()">Open</a> <!-- want "`href` runs script" -->
<form action="javascript:send()"></form> <!-- want "`action` runs script" -->
<a href="/menu">Menu</a>
"#,
    );
}

#[test]
fn active_mixed_content() {
    example(
        "active-mixed-content",
        r#"
<script src="http://cdn.example-cdn.net/lib.js"></script> <!-- want "loaded over unencrypted HTTP" -->
<link rel="stylesheet" href="http://fonts.example-cdn.net/a.css"> <!-- want "loaded over unencrypted HTTP" -->
<script src="https://cdn.example-cdn.net/lib.js"></script>
<script src="http://localhost:8080/dev.js"></script>
<link rel="canonical" href="http://site.example-cdn.net/">
<iframe src="//player.example-cdn.net/v/1" title="Video"></iframe>
"#,
    );
}

#[test]
fn passive_mixed_content() {
    example(
        "passive-mixed-content",
        r#"
<img src="http://images.example-cdn.net/a.png" alt="A"> <!-- want "loaded over unencrypted HTTP" -->
<img src="https://images.example-cdn.net/a.png" alt="A">
"#,
    );
}

#[test]
fn form_posts_over_http() {
    example(
        "form-posts-over-http",
        r#"
<form action="http://shop.example-cdn.net/login" method="post"></form> <!-- want "sent over unencrypted HTTP" -->
<form action="https://shop.example-cdn.net/login" method="post"></form>
<form action="/login" method="post"></form>
"#,
    );
}

#[test]
fn cdn_without_integrity() {
    example(
        "cdn-without-integrity",
        r#"
<script src="https://code.jquery.com/jquery-3.7.1.min.js"></script> <!-- want "from `code.jquery.com` is used without an `integrity` hash" -->
<script src="https://code.jquery.com/jquery-3.7.1.min.js" integrity="sha384-abc" crossorigin="anonymous"></script>
<link rel="stylesheet" href="https://cdn.jsdelivr.net/npm/bootstrap@5.3.3/dist/css/bootstrap.min.css"> <!-- want "from `cdn.jsdelivr.net`" -->
<script src="/js/app.js"></script>
<script src="https://www.googletagmanager.com/gtag/js?id=G-1"></script>
"#,
    );
}

#[test]
fn integrity_without_crossorigin() {
    example(
        "integrity-without-crossorigin",
        r#"
<script src="https://cdn.jsdelivr.net/npm/a@1/a.js" integrity="sha384-abc"></script> <!-- want "no `crossorigin`" -->
<script src="https://cdn.jsdelivr.net/npm/a@1/a.js" integrity="sha384-abc" crossorigin="anonymous"></script>
<script src="/js/a.js" integrity="sha384-abc"></script>
"#,
    );
}

#[test]
fn sandbox_escape() {
    example(
        "sandbox-escape",
        r#"
<iframe src="/w" title="Widget" sandbox="allow-scripts allow-same-origin"></iframe> <!-- want "can lift its sandbox" -->
<iframe src="/w" title="Widget" sandbox="allow-scripts"></iframe>
"#,
    );
}

#[test]
fn password_in_query() {
    example(
        "password-in-query",
        r#"
<form action="/login"> <!-- want "sends the password in the URL" -->
  <input type="password" name="pw" aria-label="Password">
</form>
<form action="/login" method="post">
  <input type="password" name="pw" aria-label="Password">
</form>
<form action="/search"><input name="q" aria-label="Search"></form>
"#,
    );
}

#[test]
fn credentials_in_url() {
    example(
        "credentials-in-url",
        r#"
<a href="https://admin:hunter2@intranet.example.org/">Admin</a> <!-- want "the URL holds a password" -->
<a href="mailto:someone@example.org">Mail</a>
<a href="https://user@example.org/">User only</a>
"#,
    );
}

#[test]
fn plugin_content() {
    example(
        "plugin-content",
        r#"
<object data="intro.swf" type="application/x-shockwave-flash"></object> <!-- want "the Flash content" -->
<embed src="game.SWF"> <!-- want "the Flash content" -->
<object data="chart.svg" type="image/svg+xml">Chart</object>
"#,
    );
}

#[test]
fn unsafe_referrer_policy() {
    example(
        "unsafe-referrer-policy",
        r#"
<meta name="referrer" content="unsafe-url"> <!-- want "sent to other sites" -->
<a href="https://example.org" referrerpolicy="unsafe-url">x</a> <!-- want "sent to other sites" -->
<meta name="referrer" content="strict-origin-when-cross-origin">
"#,
    );
}

#[test]
fn secret_in_hidden_input() {
    example(
        "secret-in-hidden-input",
        r#"
<input type="hidden" name="api_key" value="sk_live_4f9a2b"> <!-- want "holds a secret" -->
<input type="hidden" name="csrf_token" value="a8f9e2">
<input type="hidden" name="password" value="">
"#,
    );
}

#[test]
fn inline_script_syntax_error() {
    example(
        "inline-script-syntax-error",
        r#"
<script>
  function ready() {
    start(;  // want "the script does not parse"
  }
</script>
<script>let ok = 1;</script>
<script type="text/x-template"><div>{ not js</div></script>
<script>var x = "{{ value }}" +;</script>
"#,
    );
}

#[test]
fn inline_style_syntax_error() {
    example(
        "inline-style-syntax-error",
        r#"
<style>
  .a { color: red; }
  .b { color } /* // want "the CSS does not parse"
  */
</style>
<p style="color: red; margin 0">x</p> <!-- want "the CSS does not parse" -->
<p style="color: red; margin: 0">y</p>
<p style="{{ styles }}">z</p>
"#,
    );
}

#[test]
fn json_script_syntax_error() {
    example(
        "json-script-syntax-error",
        r#"
<script type="application/ld+json">
{"@context": "https://schema.org", "@type": "Organization",} // want "the JSON does not parse"
</script>
<script type="application/ld+json">{"@type": "Person", "name": "Ada"}</script>
<script type="importmap">{"imports": {"a": "/a.js"}}</script>
"#,
    );
}

#[test]
fn string_evaluated_as_code() {
    example(
        "string-evaluated-as-code",
        r#"
<script>
  var result = eval(input); // want "`eval` runs a string as code"
  setTimeout("tick()", 100); // want "runs as code"
  setTimeout(tick, 100);
  var f = new Function("a", "return a"); // want "builds code from a string"
</script>
"#,
    );
}

#[test]
fn document_write() {
    example(
        "document-write",
        r#"
<script>
  document.write("<p>hello</p>"); // want "blocks the page"
  document.body.append(node);
</script>
"#,
    );
    assert_eq!(count("document-write", "<script src=\"a.js\"></script>"), 0);
}

#[test]
fn unescaped_request_value_in_template() {
    example(
        "unescaped-request-value-in-template",
        r#"
<p th:utext="${param.q}">query</p> <!-- want "a value from the request is written into the page without escaping" -->
<p data-th-utext="'Hello ' + ${#request.getParameter('name')}">hello</p> <!-- want "a value from the request is written into the page without escaping" -->
<p>You searched for [(${param.q[0]})]</p> <!-- want "a value from the request is written into the page without escaping" -->
<p th:text="${param.q}">escaped</p>
<p th:utext="${article.html}">trusted content</p>
<p th:utext="${#messages.msg('welcome')}">message</p>
<p>You searched for [[${param.q}]]</p>
"#,
    );
}

#[test]
fn template_request_value_safe() {
    example(
        "template-request-value-safe",
        r#"
<p>{{ request.GET.q|safe }}</p> <!-- want "a value from the request is marked safe" -->
<p>{{ request.args.name | safe }}</p> <!-- want "a value from the request is marked safe" -->
<p>{{ request.GET.q }}</p>
<p>{{ request.GET.q|escape|safe }}</p>
<p>{{ request.user.username|safe }}</p>
<p>{{ review.body|safe }}</p>
"#,
    );
}

#[test]
fn template_autoescape_off() {
    example(
        "template-autoescape-off",
        r#"
{% autoescape off %}{{ bread.introduction }}{% endautoescape %} <!-- want "values in this block are inserted without escaping HTML" -->
{%- autoescape false -%}{{ body }}{% endautoescape %} <!-- want "values in this block are inserted without escaping HTML" -->
{% autoescape on %}{{ body }}{% endautoescape %}
"#,
    );
}

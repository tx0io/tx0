//! The rules about well-formedness, encodings and documents in general.

mod common;

use common::{count, example};

#[test]
fn several_root_elements() {
    example(
        "several-root-elements",
        r#"<a>one</a>
<b>two</b> <!-- want "this is a second one" -->
"#,
    );
}

#[test]
fn text_outside_root() {
    assert_eq!(count("text-outside-root", "<a>one</a>\nstray text\n"), 1);
    assert_eq!(count("text-outside-root", "<a>one</a>\n<!-- c -->\n"), 0);
}

#[test]
fn unescaped_ampersand() {
    example(
        "unescaped-ampersand",
        r#"<links>
  <a href="https://example.org/?a=1&b=2">x</a> <!-- want "write `&amp;`" -->
  <t>Tom & Jerry</t> <!-- want "write `&amp;`" -->
  <t>Tom &amp; Jerry &#38; &#x26;</t>
</links>
"#,
    );
}

#[test]
fn undefined_entity() {
    example(
        "undefined-entity",
        r#"<!DOCTYPE note [ <!ENTITY writer "Ada"> ]>
<note>
  <p>a&nbsp;b</p> <!-- want "`&nbsp;` is not defined" -->
  <p>&writer; &lt; &amp;</p>
</note>
"#,
    );
}

#[test]
fn duplicate_attribute() {
    example(
        "duplicate-attribute",
        r#"<root>
  <item id="1" kind="a" id="2"/> <!-- want "`id` is set twice" -->
</root>
"#,
    );
}

#[test]
fn less_than_in_value() {
    example(
        "less-than-in-value",
        r#"<root>
  <rule test="a < b"/> <!-- want "must be written `&lt;`" -->
  <rule test="a &lt; b"/>
</root>
"#,
    );
}

#[test]
fn declaration_not_first() {
    assert_eq!(count("declaration-not-first", "\n<?xml version=\"1.0\"?>\n<a/>\n"), 1);
    assert_eq!(count("declaration-not-first", "<?xml version=\"1.0\"?>\n<a/>\n"), 0);
    assert_eq!(count("declaration-not-first", "<?xml-stylesheet href=\"a.xsl\"?>\n<a/>\n"), 0);
}

#[test]
fn double_dash_in_comment() {
    example(
        "double-dash-in-comment",
        r#"<root>
  <!-- run with --verbose --> <!-- want "not allowed inside an XML comment" -->
  <!-- a plain comment -->
</root>
"#,
    );
}

#[test]
fn control_character() {
    assert_eq!(count("control-character", "<a>bell \u{7} here</a>\n"), 1);
    assert_eq!(count("control-character", "<a>escape &#27; here</a>\n"), 1);
    assert_eq!(count("control-character", "<a>tab\tand &#10;</a>\n"), 0);
}

#[test]
fn undeclared_prefix() {
    example(
        "undeclared-prefix",
        r#"<root xmlns:a="urn:a">
  <a:item/>
  <b:item/> <!-- want "the prefix `b` is not declared" -->
  <item xml:lang="en" a:kind="x"/>
</root>
"#,
    );
}

#[test]
fn cdata_end_in_text() {
    assert_eq!(count("cdata-end-in-text", "<a>x ]]> y</a>\n"), 1);
    assert_eq!(count("cdata-end-in-text", "<a><![CDATA[x ]] y]]></a>\n"), 0);
}

#[test]
fn encoding_mismatch() {
    assert_eq!(
        count("encoding-mismatch", "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>\n<a>caf\u{e9}</a>\n"),
        1
    );
    assert_eq!(
        count("encoding-mismatch", "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>\n<a>cafe</a>\n"),
        0
    );
    assert_eq!(
        count("encoding-mismatch", "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<a>caf\u{e9}</a>\n"),
        0
    );
}

#[test]
fn unknown_encoding() {
    assert_eq!(count("unknown-encoding", "<?xml version=\"1.0\" encoding=\"utf8\"?>\n<a/>\n"), 1);
    assert_eq!(count("unknown-encoding", "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<a/>\n"), 0);
}

#[test]
fn invalid_standalone() {
    assert_eq!(count("invalid-standalone", "<?xml version=\"1.0\" standalone=\"true\"?>\n<a/>\n"), 1);
    assert_eq!(count("invalid-standalone", "<?xml version=\"1.0\" standalone=\"yes\"?>\n<a/>\n"), 0);
}

#[test]
fn remote_dtd() {
    assert_eq!(
        count(
            "remote-dtd",
            "<!DOCTYPE web-app SYSTEM \"http://java.example.org/web-app.dtd\">\n<web-app/>\n"
        ),
        1
    );
    assert_eq!(
        count(
            "remote-dtd",
            "<!DOCTYPE plist PUBLIC\n  \"-//X//DTD PLIST 1.0//EN\" \"http://www.example.com/PropertyList-1.0.dtd\">\n<plist/>\n"
        ),
        0
    );
    assert_eq!(count("remote-dtd", "<!DOCTYPE note SYSTEM \"note.dtd\">\n<note/>\n"), 0);
}

#[test]
fn password_in_config() {
    example(
        "password-in-config",
        r#"<config>
  <password>s3cr3t-Pa55</password> <!-- want "the password is written in the file" -->
  <password>${db.password}</password>
  <passwordFile>/etc/pw</passwordFile>
  <property name="password" value="hunter2!x"/> <!-- want "the password is written in the file" -->
  <property name="password" value="${jdbc.password}"/>
</config>
"#,
    );
}

#[test]
fn external_entity() {
    example(
        "external-entity",
        r#"<!DOCTYPE r [ <!ENTITY secret SYSTEM "file:///etc/passwd"> ]> <!-- want "reads an external file" -->
<r>&secret;</r>
"#,
    );
}

#[test]
fn svg_script() {
    example(
        "svg-script",
        r#"<svg xmlns="http://www.w3.org/2000/svg">
  <script>alert(1)</script> <!-- want "runs script" -->
  <circle r="4"/>
</svg>
"#,
    );
}

#[test]
fn svg_event_handler() {
    example(
        "svg-event-handler",
        r#"<svg xmlns="http://www.w3.org/2000/svg">
  <circle r="4" onclick="go()"/> <!-- want "`onclick` runs script" -->
  <circle r="4"/>
</svg>
"#,
    );
}

#[test]
fn xslt_unescaped_output() {
    example(
        "xslt-unescaped-output",
        r#"<xsl:stylesheet version="1.0" xmlns:xsl="http://www.w3.org/1999/XSL/Transform">
  <xsl:template match="/">
    <xsl:value-of select="body" disable-output-escaping="yes"/> <!-- want "without escaping" -->
    <xsl:value-of select="title"/>
  </xsl:template>
</xsl:stylesheet>
"#,
    );
}

#[test]
fn todo_comment() {
    example(
        "todo-comment",
        r#"<root>
  <!-- TODO: remove the old endpoint --> <!-- want "marks unfinished work" -->
  <item/>
</root>
"#,
    );
}

#[test]
fn nesting_depth() {
    let deep = format!("{}x{}", "<a>".repeat(31), "</a>".repeat(31));
    assert_eq!(count("nesting-depth", &deep), 1);
    assert_eq!(count("nesting-depth", &format!("{}x{}", "<a>".repeat(30), "</a>".repeat(30))), 0);
}

#[test]
fn templates_that_make_xml_are_left_alone() {
    let django = "{% load i18n %}<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<feed>{{ title }}</feed>\n";
    assert_eq!(count("declaration-not-first", django), 0);
    assert_eq!(count("text-outside-root", django), 0);
    let hugo = "{{- /* c */ -}}\n{{ printf \"<?xml version=\\\"1.0\\\"?>\" | safeHTML }}\n<urlset>{{ range .Pages }}<url/>{{ end }}</urlset>\n";
    assert_eq!(count("text-outside-root", hugo), 0);
    assert_eq!(count("several-root-elements", hugo), 0);
    let erb = "<% if x %>\n<?xml version=\"1.0\"?>\n<a/>\n<% end %>\n";
    assert_eq!(count("declaration-not-first", erb), 0);
    // Without template tags the file is XML and is checked.
    assert_eq!(count("declaration-not-first", "\n<?xml version=\"1.0\"?>\n<a/>\n"), 1);
    assert_eq!(count("text-outside-root", "<a>{ one }</a>\nstray\n"), 1);
}

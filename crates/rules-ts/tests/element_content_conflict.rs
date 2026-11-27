mod common;

use common::example_tsx;

#[test]
fn element_content_conflict() {
    example_tsx(
        "element-content-conflict",
        r#"
export function Bad({ html, url }: { html: string; url: string }) {
  const a = <div dangerouslySetInnerHTML={{ __html: html }}>text</div>; // want "an element with `dangerouslySetInnerHTML` cannot also have children"
  const b = <img src={url}>caption</img>; // want "`<img>` is a void element and cannot have children"
  const c = <br children="x" />; // want "`<br>` is a void element and cannot have children"
  const d = <img src={url} />;
  return [a, b, c, d];
}
"#,
    );
}

mod common;

use common::example;

#[test]
fn unescaped_template_content() {
    example(
        "unescaped-template-content",
        r#"package p

import "html/template"

const banner = "<b>hello</b>"

func f(comment string) []template.HTML {
	return []template.HTML{
		template.HTML(comment), // want "`template.HTML` turns off escaping for a value computed at run time"
		template.HTML(banner),
		template.HTML("<br>"),
	}
}
"#,
    );
}

mod common;

use common::example;

#[test]
fn format_arguments() {
    example(
        "format-arguments",
        r#"
using System;
using System.Text;

class Report
{
    string Line(int done, int total, StringBuilder sb)
    {
        Console.WriteLine("{0} of {1}", done); // want "the format refers to 2 arguments but 1 are passed"
        sb.AppendFormat("{0}/{1}", done, total);
        var bad = string.Format("{0", done); // want "this format string has unbalanced braces and throws at run time"
        Console.WriteLine("{literal}");
        return string.Format("{0}: {2}", done, total); // want "the format refers to 3 arguments but 2 are passed"
    }
}
"#,
    );
}

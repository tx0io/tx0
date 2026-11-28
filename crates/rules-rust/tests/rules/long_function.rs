use crate::common::example_where_lines_matter;

#[test]
fn long_function() {
    let body = "    let x = 1;\n".repeat(100);
    let text = format!(
        "fn long() {{ // want \"`long` has 102 lines, more than 100\"\n{body}}}\n\nfn short() {{\n    let x = 1;\n}}\n"
    );
    example_where_lines_matter("long-function", &text);
}

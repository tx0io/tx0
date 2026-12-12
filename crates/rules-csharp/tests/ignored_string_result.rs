mod common;

use common::example;

#[test]
fn ignored_string_result() {
    example(
        "ignored-string-result",
        r#"
class Names
{
    string Clean(string name)
    {
        name.Trim(); // want "the result of `Trim` is ignored; strings never change"
        name.ToUpperInvariant(); // want "the result of `ToUpperInvariant` is ignored; strings never change"
        name = name.Trim();
        return name.Substring(1);
    }

    void Layout(Cell cell, Table table)
    {
        cell.PadRight(2);
        table.Header.PadLeft(1);
    }
}

static class CellExtensions
{
    public static T PadRight<T>(this T cell, int n) where T : Cell => cell;
}
"#,
    );
}

mod common;

use common::example;

#[test]
fn compare_to_sign() {
    example(
        "compare-to-sign",
        r#"
class Sort
{
    bool Greater(string a, string b, int x, int y)
    {
        if (string.Compare(a, b) == 1) // want "the result of a comparison is tested for being exactly 1"
        {
            return true;
        }
        return x.CompareTo(y) == -1 || a.CompareTo(b) > 0; // want "the result of a comparison is tested for being exactly -1"
    }
}
"#,
    );
}

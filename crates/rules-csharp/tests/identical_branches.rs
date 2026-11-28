mod common;

use common::example_where_comments_matter;

#[test]
fn identical_branches() {
    example_where_comments_matter(
        "identical-branches",
        r#"
class Branches
{
    int Pick(bool fast, int a)
    {
        if (fast) { a = Compute(a); } // want "both branches of this `if` are the same"
        else { a = Compute(a); }
        var b = fast ? a : a; // want "both results of this conditional are `a`"
        if (fast)
        {
            return 1;
        }
        else
        {
            return 1;
        }
    }

    int Compute(int x) => x;
}
"#,
    );
}

mod common;

use common::example_where_comments_matter;

#[test]
fn empty_block() {
    example_where_comments_matter(
        "empty-block",
        r#"
class Branches
{
    void Run(bool a, int[] items)
    {
        if (a) { } // want "this block is empty"
        else
        {
            // Nothing to do when not set.
        }
        foreach (var item in items) { } // want "this block is empty"
        while (Next())
        {
        }
    }

    bool Next() => false;
}
"#,
    );
}

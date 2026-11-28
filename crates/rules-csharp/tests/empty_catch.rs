mod common;

use common::example_where_comments_matter;

#[test]
fn empty_catch() {
    example_where_comments_matter(
        "empty-catch",
        r#"
using System;
using System.IO;

class Files
{
    void Read()
    {
        try
        {
            File.Delete("x");
        }
        catch (IOException) { } // want "the exception is caught and ignored"
        try
        {
            File.Delete("y");
        }
        catch (IOException)
        {
            // The file may already be gone.
        }
        try
        {
            File.Delete("z");
        }
        catch (OperationCanceledException)
        {
        }
    }
}
"#,
    );
}

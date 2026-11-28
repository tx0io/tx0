mod common;

use common::example;

#[test]
fn recursive_method() {
    example(
        "recursive-method",
        r#"
class Repository
{
    public string Find(int id)
    {
        return Find(id); // want "`Find` calls itself with the same arguments and recurses forever"
    }

    public void Save(string item) => this.Save(item); // want "`Save` calls itself with the same arguments and recurses forever"

    public int Depth(int n) => n == 0 ? 0 : Depth(n - 1);
}
"#,
    );
}

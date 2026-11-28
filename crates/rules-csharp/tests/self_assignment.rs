mod common;

use common::example;

#[test]
fn self_assignment() {
    example(
        "self-assignment",
        r#"
class Account
{
    private int balance;
    private string name;

    void Set(int amount, string name)
    {
        balance = balance; // want "`balance` is assigned to itself"
        this.name = this.name; // want "`this.name` is assigned to itself"
        this.name = name;
        balance += balance;
    }
}
"#,
    );
}

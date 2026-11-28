mod common;

use common::example;

#[test]
fn lambda_unsubscribe() {
    example(
        "lambda-unsubscribe",
        r#"
using System;

class Form
{
    public event EventHandler Click;
    private EventHandler handler;

    void Wire()
    {
        Click += (s, e) => Save();
        Click -= (s, e) => Save(); // want "removing a new lambda from an event removes nothing"
        Click -= delegate { Save(); }; // want "removing a new lambda from an event removes nothing"
        Click -= handler;
    }

    void Save() { }
}
"#,
    );
}

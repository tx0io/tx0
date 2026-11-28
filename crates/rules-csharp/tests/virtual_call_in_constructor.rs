mod common;

use common::example;

#[test]
fn virtual_call_in_constructor() {
    example(
        "virtual-call-in-constructor",
        r#"
abstract class Widget
{
    protected Widget()
    {
        Initialize(); // want "the constructor calls the virtual method `Initialize`, which a subclass may override"
        Layout(); // want "the constructor calls the virtual method `Layout`, which a subclass may override"
        Measure();
    }

    protected abstract void Initialize();
    protected virtual void Layout() { }
    private void Measure() { }
}

sealed class Label
{
    public Label() { Draw(); }
    public void Draw() { }
}
"#,
    );
}

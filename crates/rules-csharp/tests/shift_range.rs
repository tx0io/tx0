mod common;

use common::example;

#[test]
fn shift_range() {
    example(
        "shift-range",
        r#"
class Bits
{
    long Run(int x, long y)
    {
        var a = 1 << 32; // want "shifting by 32 shifts by 0 because the count is masked to the width of the value"
        var b = x >> 40; // want "shifting by 40 shifts by 8 because the count is masked to the width of the value"
        var c = y << 40;
        var d = y << 64; // want "shifting by 64 shifts by 0 because the count is masked to the width of the value"
        return a + b + c + d + (1L << 40);
    }
}
"#,
    );
}

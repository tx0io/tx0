mod common;

use common::example;

#[test]
fn isinstance_bad_class() {
    example(
        "isinstance-bad-class",
        r#"
def check(value, kinds):
    if isinstance(value, 'str'):  # want "`isinstance` raises `TypeError` for `'str'`, which is a string"
        return 1
    if isinstance(value, list[int]):  # want "which is a parameterized generic"
        return 2
    if isinstance(value, [int, float]):  # want "which is a list; a tuple is meant"
        return 3
    if issubclass(value, (int, "x")):  # want "`issubclass` raises `TypeError`"
        return 4
    if isinstance(value, (int, float)) or isinstance(value, kinds) or isinstance(value, int | None):
        return 5
    if TYPE_CHECKING:
        assert isinstance(value, list[int])
    return 0
"#,
    );
}

mod common;

use common::example;
use tx0_rule::testing::run;

#[test]
fn function_naming() {
    example(
        "function-naming",
        r#"
def loadFile(path):  # want "the function `loadFile` is not written in snake_case"
    def innerHelper():  # want "the function `innerHelper` is not written in snake_case"
        pass
    return path


def load_file(path):
    return path


def _private_2(x):
    return x


class Reader:
    def readAll(self):
        pass
"#,
    );
}

#[test]
fn method_naming() {
    example(
        "method-naming",
        r#"
class Reader:
    def readAll(self):  # want "the method `readAll` is not written in snake_case"
        pass

    def read_all(self):
        pass

    def setUp(self):
        pass

    def visit_FunctionDef(self, node):
        pass

    @override
    def getValue(self):
        pass


def loadFile(path):
    return path
"#,
    );
}

#[test]
fn class_naming() {
    example(
        "class-naming",
        r#"
class http_server:  # want "the class `http_server` is not written in PascalCase"
    pass


class HTTPServer:
    pass


class _Private:
    pass


class IO:
    pass
"#,
    );
}

#[test]
fn variable_naming() {
    example(
        "variable-naming",
        r#"
TOTAL = 0


def count(items):
    itemCount = 0  # want "the variable `itemCount` is not written in snake_case"
    for currentItem in items:  # want "the variable `currentItem` is not written in snake_case"
        itemCount += 1
    X = 1
    df = items
    item_count = itemCount
    return item_count + X
"#,
    );
}

#[test]
fn parameter_naming() {
    example(
        "parameter-naming",
        r#"
def resize(image, newWidth, *extra_args, **kw):  # want "the parameter `newWidth` is not written in snake_case"
    pass


def plot(X, y, max_depth):
    pass


class View:
    @override
    def render(self, requestContext):
        pass
"#,
    );
}

#[test]
fn class_attribute_naming() {
    example(
        "class-attribute-naming",
        r#"
class Config:
    maxSize = 10  # want "the class attribute `maxSize` is written in neither snake_case nor UPPER_CASE"
    MAX_SIZE = 10
    default_name: str = "x"
    __slots__ = ()


class Color(Enum):
    Red = 1
    lightBlue = 2
"#,
    );
}

#[test]
fn module_naming() {
    let pack = tx0_python_rules::pack_with(Vec::new());
    let rule = common::rule("module-naming");
    let check = |path: &str| -> Vec<String> {
        let effective = tx0_config::Effective {
            rule: rule.info().id.clone(),
            level: tx0_config::Level::Warning,
            params: std::collections::BTreeMap::new(),
            because: Vec::new(),
        };
        let today = tx0_diagnostics::suppress::Date { year: 2026, month: 1, day: 1 };
        tx0_rule::check_file(&pack, &[(rule.as_ref(), &effective)], path, "import os\n", today)
            .findings
            .into_iter()
            .map(|f| f.message)
            .collect()
    };
    assert_eq!(check("src/myModule.py"), ["the file name `myModule.py` is not written in snake_case"]);
    assert_eq!(
        check("tools/build-docs.py"),
        ["the file name `build-docs.py` cannot be imported as a module"]
    );
    for path in ["src/my_module.py", "pkg/__init__.py", "pkg/__main__.py", "stubs/os.pyi", "a/_private2.py"] {
        assert!(check(path).is_empty(), "{path}");
    }
    assert!(run(&pack, rule.as_ref(), "").findings.is_empty());
}

#[test]
fn type_variable_name_mismatch() {
    example(
        "type-variable-name-mismatch",
        r#"
from typing import NewType, ParamSpec, TypeVar
import typing

T = TypeVar("U")  # want "the TypeVar assigned to `T` is named `U`"
P = ParamSpec("P")
UserId = NewType("UserID", int)  # want "the NewType assigned to `UserId` is named `UserID`"
K = typing.TypeVar("K", bound=str)
V_co = TypeVar("V_co", covariant=True)
"#,
    );
}

#[test]
fn case_only_name_clash() {
    example(
        "case-only-name-clash",
        r#"
class Client:
    timeout = 3

    def get_url(self):
        pass

    def get_URL(self):  # want "`get_URL` differs from the member `get_url` only in upper and lower case"
        pass

    TIMEOUT = 5  # want "`TIMEOUT` differs from the member `timeout`"

    @property
    def name(self):
        pass

    @name.setter
    def name(self, value):
        pass
"#,
    );
}

#[test]
fn member_named_after_class() {
    example(
        "member-named-after-class",
        r#"
class Item:
    item = None  # want "the member `item` repeats the name of its class"

    def __init__(self):
        pass


class Order:
    def order(self):  # want "the member `order` repeats the name of its class"
        pass

    def orders(self):
        pass
"#,
    );
}

#[test]
fn ambiguous_name() {
    example(
        "ambiguous-name",
        r#"
def total(values, O):  # want "the name `O` is easy to confuse"
    l = len(values)  # want "the name `l` is easy to confuse"
    l = l + 1
    for I in values:  # want "the name `I` is easy to confuse"
        pass
    return obj.l + length
"#,
    );
}

#[test]
fn exception_name_suffix() {
    example(
        "exception-name-suffix",
        r#"
class InvalidInput(Exception):  # want "the exception class `InvalidInput` does not end in `Error`"
    pass


class Timeout(errors.NetworkError):  # want "the exception class `Timeout` does not end"
    pass


class ParseError(ValueError):
    pass


class DeprecatedWarning(UserWarning):
    pass


class Handler(object):
    pass
"#,
    );
}

/// Checks a rule on an annotated example without the variant that adds code before it, for
/// rules about the start of a file.
fn example_at_start(name: &str, text: &str) {
    let setup = tx0_rule::testing::Setup { path: "a.py", ..tx0_rule::testing::Setup::default() };
    common::example_as(name, &setup, &["declarations before"], text);
}

#[test]
fn undocumented_module() {
    example_at_start("undocumented-module", "import os  # want \"this module has no docstring\"\n");
    example_at_start("undocumented-module", "\"\"\"Tools for reading files.\"\"\"\nimport os\n");
    example_at_start("undocumented-module", "");
}

#[test]
fn undocumented_class() {
    example(
        "undocumented-class",
        r#"
class Reader:  # want "this public class has no docstring"
    class Options:  # want "this public class has no docstring"
        pass


class Writer:
    """Writes files."""


class _Hidden:
    class Inner:
        pass


def make():
    class Local:
        pass
    return Local
"#,
    );
}

#[test]
fn undocumented_function() {
    example(
        "undocumented-function",
        r#"
def load(path):  # want "this public function has no docstring"
    def helper():
        pass
    return helper


def save(path):
    """Save the file."""


def _internal():
    pass


class Reader:
    """Reads."""

    def read(self):  # want "this public function has no docstring"
        pass

    def __init__(self):
        pass

    @overload
    def get(self, x: int) -> int: ...

    @value.setter
    def value(self, v):
        pass
"#,
    );
}

#[test]
fn module_naming_example() {
    // The finding is at the start of the file, which a declaration put before would take.
    let setup = tx0_rule::testing::Setup { path: "src/myModule.py", ..tx0_rule::testing::Setup::default() };
    common::example_as(
        "module-naming",
        &setup,
        &["declarations before"],
        "import os  # want \"the file name `myModule.py` is not written in snake_case\"\nx = os.sep\n",
    );
}

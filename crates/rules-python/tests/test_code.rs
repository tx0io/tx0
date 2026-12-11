mod common;

use common::example;

#[test]
fn test_class_collects_nothing() {
    example(
        "test-class-collects-nothing",
        r#"
import unittest

class ParserTests(unittest.TestCase):  # want "this test case has no method whose name starts with `test`"
    def check_parse(self):
        self.assertTrue(True)

class Shared(unittest.TestCase):
    def helper(self):
        return 1

class Derived(Shared):
    def test_one(self):
        self.assertEqual(self.helper(), 1)

class BaseCase(unittest.TestCase):
    pass

class Good(unittest.TestCase):
    def test_it(self):
        pass
"#,
    );
}

#[test]
fn assertion_in_try_caught() {
    example(
        "assertion-in-try-caught",
        r#"
import pytest

def test_value(x):
    try:
        assert x == 1  # want "catches the `AssertionError` this check raises"
    except AssertionError:
        pass
    try:
        assert x
    except KeyError:
        pass

def helper(x):
    try:
        assert x
    except Exception:
        pass
"#,
    );
}

#[test]
fn assertion_literal_type_mismatch() {
    example(
        "assertion-literal-type-mismatch",
        r#"
import unittest

class T(unittest.TestCase):
    def test_it(self):
        self.assertEqual("1", 1)  # want "a string and a number are never equal"
        self.assertEqual(1, 1.0)
        self.assertNotEqual(b"x", "x")  # want "bytes and a string are never equal"

def test_plain(value):
    assert value == "3"
    assert 3 == "3"  # want "a number and a string are never equal"
"#,
    );
}

#[test]
fn self_comparing_assertion() {
    example(
        "self-comparing-assertion",
        r#"
import unittest

class T(unittest.TestCase):
    def test_it(self):
        x = compute()
        self.assertEqual(x, x)  # want "both arguments of this assertion are the same expression"
        self.assertIs(x.a, x.a)  # want "both arguments"
        self.assertEqual(next(it), next(it))
        self.assertEqual(x, 3)
"#,
    );
}

#[test]
fn assertion_after_raising_call() {
    example(
        "assertion-after-raising-call",
        r#"
import pytest
import unittest

def test_parse():
    with pytest.raises(ValueError):
        parse("x")
        assert False  # want "comes after the statement expected to raise"
    with pytest.raises(ValueError):
        parse("x")
    assert True

class T(unittest.TestCase):
    def test_it(self):
        with self.assertRaises(KeyError):
            {}["a"]
            self.assertEqual(1, 2)  # want "comes after the statement expected to raise"
"#,
    );
}

#[test]
fn test_passes_by_returning() {
    example(
        "test-passes-by-returning",
        r#"
import pytest
import sys

def test_unix():
    if sys.platform == "win32":  # want "this early `return` makes the test pass"
        return
    assert True

def test_other():
    if sys.platform == "win32":
        do()
    assert True

def helper():
    if sys.platform == "win32":
        return
"#,
    );
}

#[test]
fn raises_broad_exception() {
    example(
        "raises-broad-exception",
        r#"
import pytest

def test_it():
    with pytest.raises(Exception):  # want "expecting `Exception` lets any error pass"
        run()
    with pytest.raises(Exception, match="bad input"):
        run()
    with pytest.raises(ValueError):
        run()
"#,
    );
}

#[test]
fn try_fail_instead_of_raises() {
    example(
        "try-fail-instead-of-raises",
        r#"
import pytest

def test_it(self):
    try:
        run()
        pytest.fail("no error")  # want "`try` with `fail` checks for an exception by hand"
    except ValueError:
        pass
    try:
        run()
    except ValueError:
        pytest.fail("raised")
"#,
    );
}

#[test]
fn autouse_fixture_with_params() {
    example(
        "autouse-fixture-with-params",
        r#"
import pytest

@pytest.fixture(autouse=True, params=["a", "b"])  # want "runs every test in its scope once per parameter"
def backend(request):
    return request.param

@pytest.fixture(params=["a", "b"])
def other(request):
    return request.param
"#,
    );
}

#[test]
fn getfixturevalue_literal() {
    example(
        "getfixturevalue-literal",
        r#"
def test_it(request, name):
    db = request.getfixturevalue("db")  # want "a fixture with a fixed name can be asked for as a parameter"
    other = request.getfixturevalue(name)
    return db, other
"#,
    );
}

#[test]
fn fixture_yields_twice() {
    example(
        "fixture-yields-twice",
        r#"
import pytest

@pytest.fixture
def conn(flag):
    if flag:
        yield 1
    else:
        yield 2

@pytest.fixture
def twice():
    yield 1
    yield 2  # want "this fixture can reach a second `yield`"

@pytest.fixture
def early(flag):
    if flag:
        yield 1
        return
    yield 2

@pytest.fixture
def single():
    yield 1
    cleanup()
"#,
    );
}

#[test]
fn environ_changed_in_test() {
    example(
        "environ-changed-in-test",
        r#"
import os
import pytest

def test_config():
    os.environ["MODE"] = "test"  # want "this change to `os.environ` outlives the test"
    os.environ.update({"A": "1"})  # want "this change to `os.environ`"
    value = os.environ["MODE"]
    assert value

def setup_env():
    os.environ["MODE"] = "dev"
"#,
    );
}

#[test]
fn parametrize_without_cases() {
    example(
        "parametrize-without-cases",
        r#"
import pytest

@pytest.mark.parametrize("value", [])  # want "with no cases, this parametrized test never runs"
def test_a(value):
    assert value

@pytest.mark.parametrize("value", [1, 2])
def test_b(value):
    assert value
"#,
    );
}

#[test]
fn plugins_outside_conftest() {
    example(
        "plugins-outside-conftest",
        r#"
pytest_plugins = ["myplugin"]  # want "`pytest_plugins` is read from the root `conftest.py`"

def test_it():
    pytest_plugins = 1
    assert pytest_plugins
"#,
    );
}

#[test]
fn temp_factory_in_test() {
    example(
        "temp-factory-in-test",
        r#"
import pytest

def test_write(tmp_path_factory):  # want "this test can use `tmp_path` instead of a session-wide factory"
    path = tmp_path_factory.mktemp("x")
    assert path

@pytest.fixture(scope="session")
def data_dir(tmp_path_factory):
    return tmp_path_factory.mktemp("data")
"#,
    );
}

#[test]
fn assert_joined_conditions() {
    example(
        "assert-joined-conditions",
        r#"
import pytest

def test_it(a, b):
    assert a and b  # want "one `assert` per condition shows which one failed"
    assert a or b
    assert a

def check(a, b):
    assert a and b
"#,
    );
}

#[test]
fn mark_on_fixture() {
    example(
        "mark-on-fixture",
        r#"
import pytest

@pytest.mark.usefixtures("db")  # want "a mark on a fixture has no effect"
@pytest.fixture
def client():
    return 1

@pytest.mark.slow
def test_it(client):
    assert client
"#,
    );
}

#[test]
fn warns_broad_warning() {
    example(
        "warns-broad-warning",
        r#"
import pytest

def test_it():
    with pytest.warns(Warning):  # want "expecting `Warning` lets any warning pass"
        run()
    with pytest.warns(DeprecationWarning):
        run()
    with pytest.warns(Warning, match="old"):
        run()
"#,
    );
}

#[test]
fn assert_false_in_test() {
    example(
        "assert-false-in-test",
        r#"
import pytest

def test_it(x):
    if x:
        assert False  # want "`assert False` vanishes under `-O`"
    assert x

def helper():
    assert False
"#,
    );
}

#[test]
fn fixture_addfinalizer() {
    example(
        "fixture-addfinalizer",
        r#"
import pytest

@pytest.fixture
def server(request):
    s = start()
    request.addfinalizer(s.stop)  # want "this teardown can follow a `yield` in the fixture"
    return s

def other(request):
    request.addfinalizer(stop)
"#,
    );
}

#[test]
fn patch_with_constant_lambda() {
    example(
        "patch-with-constant-lambda",
        r#"
from unittest import mock

def test_it():
    with mock.patch("app.now", lambda: 3):  # want "a lambda returning a fixed value can be `return_value=`"
        run()
    with mock.patch.object(app, "now", new=lambda *a, **k: None):  # want "a lambda returning a fixed value"
        run()
    with mock.patch("app.double", lambda x: x * 2):
        run()
    with mock.patch("app.now", return_value=3):
        run()
"#,
    );
}

#[test]
fn fixture_parentheses_mixed() {
    example(
        "fixture-parentheses-mixed",
        r#"
import pytest

@pytest.fixture
def a():
    return 1

@pytest.fixture()  # want "this file writes `@pytest.fixture` without parentheses elsewhere"
def b():
    return 2

@pytest.fixture(scope="module")
def c():
    return 3
"#,
    );
}

#[test]
fn bare_pytest_helper_names() {
    example(
        "bare-pytest-helper-names",
        r#"
from pytest import raises, fixture  # want "import `pytest` and use its functions through it"
from pytest import MonkeyPatch
import pytest
"#,
    );
}

#[test]
fn several_calls_in_raises_block() {
    example(
        "several-calls-in-raises-block",
        r#"
import pytest

def test_it():
    with pytest.raises(ValueError):  # want "2 statements in this block could raise"
        data = load()
        parse(data)
    data = load()
    with pytest.raises(ValueError):
        parse(data)
"#,
    );
}

#[test]
fn generator_fixture_without_cleanup() {
    example(
        "generator-fixture-without-cleanup",
        r#"
import pytest

@pytest.fixture
def value():
    v = make()
    yield v  # want "nothing follows this `yield`"

@pytest.fixture
def conn():
    c = connect()
    yield c
    c.close()

@pytest.fixture
def ctx():
    with open("x") as f:
        yield f

def opened():
    f = open("x")
    yield f
    f.close()

@pytest.fixture
def delegated():
    yield from opened()
"#,
    );
}

#[test]
fn test_parameter_default() {
    example(
        "test-parameter-default",
        r#"
import pytest

def test_it(db, retries=3):  # want "pytest does not fill a test parameter that has a default"
    assert db

def helper(x=1):
    return x
"#,
    );
}

#[test]
fn fixture_positional_options() {
    example(
        "fixture-positional-options",
        r#"
import pytest

@pytest.fixture("module")  # want "fixture options are keyword-only"
def db():
    return 1

@pytest.fixture(scope="module")
def other():
    return 1
"#,
    );
}

#[test]
fn patch_without_spec() {
    example(
        "patch-without-spec",
        r#"
from unittest import mock

def test_it():
    with mock.patch("app.send"):  # want "this mock accepts any call"
        run()
    with mock.patch("app.send", autospec=True):
        run()
    with mock.patch.object(app, "send", return_value=1):
        run()
    with mock.patch("app.send", fake):
        run()
"#,
    );
}

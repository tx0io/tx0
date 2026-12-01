mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn naive_datetime_now() {
    example(
        "naive-datetime-now",
        r#"
import datetime as dt
from datetime import datetime, timezone

a = datetime.now()  # want "`datetime.now()` returns a local time without a time zone"
b = dt.datetime.today()  # want "`datetime.today()` returns a local time"
c = datetime.now(timezone.utc)
d = dt.date.today()
e = now()
"#,
    );
}

#[test]
fn deprecated_logger_warn() {
    example(
        "deprecated-logger-warn",
        r#"
import logging
import warnings

logger = logging.getLogger(__name__)
logging.warn("old")  # want "`warn` is a deprecated alias of `warning`"
logger.warn("old")  # want "`warn` is a deprecated alias of `warning`"
warnings.warn("fine")
logger.warning("fine")
"#,
    );
    assert_eq!(
        fixed("deprecated-logger-warn", "self.log.warn(x)\n"),
        ("self.log.warning(x)\n".to_owned(), vec![Applicability::Unsafe])
    );
}

#[test]
fn error_log_without_traceback() {
    example(
        "error-log-without-traceback",
        r#"
import logging

log = logging.getLogger(__name__)

def load(path):
    try:
        return open(path).read()
    except OSError:
        log.error("cannot read %s", path)  # want "`error` in an `except` block drops the traceback"
        log.error("cannot read", exc_info=True)
        log.exception("cannot read")
    log.error("outside")
"#,
    );
}

#[test]
fn eager_log_formatting() {
    example(
        "eager-log-formatting",
        r#"
import logging

logger = logging.getLogger(__name__)

def run(state):
    logger.debug(f"state {state}")  # want "the message is formatted with an f-string"
    logger.info("state %s" % state)  # want "the message is formatted with `%`"
    logger.warning("state {}".format(state))  # want "the message is formatted with `format`"
    logger.debug("state %s", state)
    print(f"state {state}")
"#,
    );
}

#[test]
fn open_without_encoding() {
    example(
        "open-without-encoding",
        r#"
def read(path, mode):
    a = open(path)  # want "this file is opened in text mode without `encoding=`"
    b = open(path, "w")  # want "this file is opened in text mode"
    c = open(path, "rb")
    d = open(path, encoding="utf-8")
    e = open(path, mode)
    f = open(path, mode="wb")
    return a, b, c, d, e, f
"#,
    );
}

#[test]
fn subprocess_run_unchecked() {
    example(
        "subprocess-run-unchecked",
        r#"
import subprocess
from subprocess import run

subprocess.run(["ls"])  # want "without `check=True` a failing command raises nothing"
run(["ls"], capture_output=True)  # want "without `check=True`"
subprocess.run(["ls"], check=True)
subprocess.run(["ls"], check=False)
runner.run(["ls"])
"#,
    );
}

#[test]
fn removed_stdlib_api() {
    example(
        "removed-stdlib-api",
        r#"
import imp  # want "the module `imp` was removed from the standard library in Python 3.12"
import os, telnetlib  # want "the module `telnetlib` was removed from the standard library in Python 3.13"
from distutils.core import setup  # want "the module `distutils` was removed"
from importlib import util
import inspect

try:
    import cgi
except ImportError:
    cgi = None

spec = inspect.getargspec(util)  # want "`inspect.getargspec` was removed in Python 3.11; use `inspect.signature`"
"#,
    );
}

#[test]
fn removed_unittest_alias() {
    example(
        "removed-unittest-alias",
        r#"
import unittest

class TestMath(unittest.TestCase):
    def test_add(self):
        self.assertEquals(1 + 1, 2)  # want "`assertEquals` was removed in Python 3.12; its name is `assertEqual`"
        self.failUnless(True)  # want "its name is `assertTrue`"
        self.assertDictContainsSubset({}, {})  # want "`assertDictContainsSubset` was removed in Python 3.12; compare the items instead"
        self.assertEqual(1, 1)
        other.assertEquals(1, 1)
"#,
    );
    assert_eq!(
        fixed("removed-unittest-alias", "import unittest\nself.assertRegexpMatches(a, b)\n"),
        ("import unittest\nself.assertRegex(a, b)\n".to_owned(), vec![Applicability::Safe])
    );
    example(
        "removed-unittest-alias",
        r"
import unittest


class Base(unittest.TestCase):
    def assertEquals(self, a, b):
        pass

    def test(self):
        self.assertEquals(1, 1)
",
    );
}

#[test]
fn mock_check_without_assert() {
    example(
        "mock-check-without-assert",
        r#"
from unittest import mock

def test_send(client):
    client.send = mock.Mock()
    client.send.called_once_with(1)  # want "`called_once_with` only makes another mock; the check is `assert_called_once_with`"
    client.send.assert_called_once_wiht(1)  # want "`assert_called_once_wiht` is not a mock assertion"
    client.send.assert_called_once_with(1)
    client.send.not_called()  # want "the check is `assert_not_called`"
    ok = client.send.called_once_with(1)
    client.send.assert_called_once  # want "`assert_called_once` is named but not called, so it checks nothing"
    client.send.assert_called_with  # want "is named but not called"
    check = client.send.assert_called_once
    client.send.assert_not_called()
"#,
    );
    let (out, applicabilities) = fixes::fixed(
        "mock-check-without-assert",
        "def test_send(m):\n    m.assert_called_once\n    m.assert_not_awaited\n",
    );
    assert_eq!(out, "def test_send(m):\n    m.assert_called_once()\n    m.assert_not_awaited()\n");
    assert_eq!(applicabilities, [tx0_diagnostics::Applicability::Unsafe; 2]);
}

#[test]
fn pytest_yield_fixture() {
    example(
        "pytest-yield-fixture",
        r#"
import pytest

@pytest.yield_fixture  # want "`pytest.yield_fixture` is a removed alias of `pytest.fixture`"
def db():
    yield 1

@pytest.fixture
def cache():
    yield 2
"#,
    );
    assert_eq!(
        fixed("pytest-yield-fixture", "import pytest\n@pytest.yield_fixture()\ndef f():\n    yield\n"),
        ("import pytest\n@pytest.fixture()\ndef f():\n    yield\n".to_owned(), vec![Applicability::Unsafe])
    );
}

#[test]
fn default_fixture_scope() {
    example(
        "default-fixture-scope",
        r#"
import pytest

@pytest.fixture(scope="function")  # want "is the default scope of a fixture"
def db():
    return 1

@pytest.fixture(scope="module")
def cache():
    return 2
"#,
    );
}

#[test]
fn duplicate_parametrize_case() {
    example(
        "duplicate-parametrize-case",
        r#"
import pytest

@pytest.mark.parametrize("a, b", [
    (1, 2),
    (2, 3),
    (1, 2),  # want "this case is listed before in the same `parametrize`"
])
def test_add(a, b):
    pass

@pytest.mark.parametrize("x", [1, 2, 3])
def test_x(x):
    pass
"#,
    );
}

#[test]
fn vague_test_assertion() {
    example(
        "vague-test-assertion",
        r#"
import unittest

class TestThings(unittest.TestCase):
    def test_it(self):
        self.assertTrue(a == b)  # want "`assertEqual` reports both values where `assertTrue` does not"
        self.assertFalse(x in items)  # want "`assertNotIn` reports both values"
        self.assertTrue(x is None)  # want "`assertIsNone` reports both values"
        self.assertTrue(isinstance(x, int))  # want "`assertIsInstance` reports both values"
        self.assertEqual(x, None)  # want "`assertIsNone` reports both values where `assertEqual` does not"
        self.assertTrue(x)
        self.assertEqual(a, b)
"#,
    );
}

#[test]
fn skip_without_reason() {
    example(
        "skip-without-reason",
        r#"
import pytest

@pytest.mark.skip  # want "this test is skipped without a reason"
def test_a():
    pass

@pytest.mark.xfail()  # want "this test is expected to fail without a reason"
def test_b():
    pass

@pytest.mark.skip(reason="flaky on CI")
def test_c():
    pytest.skip()  # want "this test is skipped without a reason"
    pytest.skip("not on Windows")
"#,
    );
}

#[test]
fn django_nullable_text_field() {
    example(
        "django-nullable-text-field",
        r#"
from django.db import models

class Book(models.Model):
    title = models.CharField(max_length=100, null=True)  # want "this `CharField` can store both `NULL` and the empty string"
    body = models.TextField(null=True, blank=True)  # want "this `TextField` can store both"
    isbn = models.CharField(max_length=13, null=True, unique=True)
    year = models.IntegerField(null=True)
"#,
    );
}

#[test]
fn django_locals_context() {
    example(
        "django-locals-context",
        r#"
from django.shortcuts import render

def page(request):
    title = "x"
    return render(request, "page.html", locals())  # want "`locals()` gives the template every local variable"

def other(request):
    return render(request, "page.html", {"title": "x"})
"#,
    );
}

#[test]
fn django_form_all_fields() {
    example(
        "django-form-all-fields",
        r#"
from django import forms

class BookForm(forms.ModelForm):
    class Meta:
        model = Book
        fields = "__all__"  # want "`__all__` accepts every model field"

class AuthorForm(forms.ModelForm):
    class Meta:
        model = Author
        exclude = ["created"]  # want "`exclude` accepts every model field not listed"

class SafeForm(forms.ModelForm):
    class Meta:
        model = Book
        fields = ["title"]
"#,
    );
}

#[test]
fn django_model_without_str() {
    example(
        "django-model-without-str",
        r#"
from django.db import models

class Book(models.Model):  # want "this model has no `__str__`"
    title = models.CharField(max_length=100)

class Author(models.Model):
    name = models.CharField(max_length=100)

    def __str__(self):
        return self.name

class Base(models.Model):
    class Meta:
        abstract = True
"#,
    );
}

mod common;

use common::{example, example_at};

#[test]
fn lxml_entity_expansion() {
    example(
        "lxml-entity-expansion",
        r#"
from lxml import etree

parser = etree.XMLParser()  # want "this parser expands the entities a document declares"
safe = etree.XMLParser(resolve_entities=False)
tree = etree.parse(path)  # want "the default parser of `lxml` expands the entities"
root = etree.fromstring(data, safe)
other = etree.fromstring(data, parser=safe)
"#,
    );
}

#[test]
fn cookie_without_flags() {
    example(
        "cookie-without-flags",
        r#"
def login(response, token):
    response.set_cookie("session", token)  # want "this cookie is set without `secure` and `httponly`"
    response.set_cookie("session", token, secure=True)  # want "this cookie is set without `httponly`"
    response.set_cookie("theme", "dark", secure=True, httponly=False)
    jar.set_cookie(cookie)
"#,
    );
}

#[test]
fn cors_any_origin() {
    example(
        "cors-any-origin",
        r#"
from flask_cors import CORS
from fastapi.middleware.cors import CORSMiddleware

CORS(app)  # want "`CORS(app)` without `origins` lets every origin read the responses"
CORS(app, origins=["https://example.com"])
app.add_middleware(CORSMiddleware, allow_origins=["*"])  # want "every origin may read the responses"
CORS_ALLOW_ALL_ORIGINS = True  # want "this setting lets every origin read the responses"
response.headers["Access-Control-Allow-Origin"] = "*"  # want "this header lets every origin read the response"
"#,
    );
}

#[test]
fn csrf_check_off() {
    example(
        "csrf-check-off",
        r#"
from django.views.decorators.csrf import csrf_exempt


@csrf_exempt  # want "this view accepts requests without a CSRF token"
def hook(request):
    pass


WTF_CSRF_ENABLED = False  # want "this setting turns off CSRF protection"
app.config["WTF_CSRF_ENABLED"] = False  # want "this setting turns off CSRF protection"
app.config["WTF_CSRF_ENABLED"] = True
"#,
    );
}

#[test]
fn tar_extract_without_filter() {
    example(
        "tar-extract-without-filter",
        r#"
import shutil
import tarfile


def unpack(path, target):
    with tarfile.open(path) as archive:
        archive.extractall(target)  # want "this archive is extracted without `filter`"
    tar = tarfile.open(path)
    tar.extractall(target, filter="data")
    tar.extract("a", target)  # want "this archive is extracted without `filter`"
    shutil.unpack_archive(path, target)  # want "this archive is extracted without `filter`"
    zipped.extractall(target)
"#,
    );
}

#[test]
fn constant_salt() {
    example(
        "constant-salt",
        r#"
import hashlib
import os

a = hashlib.pbkdf2_hmac("sha256", password, b"static", 100000)  # want "this salt is written in the source"
b = hashlib.scrypt(password, salt=b"pepper", n=2, r=8, p=1)  # want "this salt is written in the source"
c = hashlib.pbkdf2_hmac("sha256", password, os.urandom(16), 100000)
"#,
    );
}

#[test]
fn constant_iv() {
    example(
        "constant-iv",
        r#"
from Crypto.Cipher import AES
from cryptography.hazmat.primitives.ciphers import modes

a = AES.new(key, AES.MODE_CBC, iv=b"0123456789abcdef")  # want "this IV or nonce is written in the source"
b = modes.CBC(b"0123456789abcdef")  # want "this IV or nonce is written in the source"
c = modes.CBC(os.urandom(16))
d = AES.new(key, AES.MODE_GCM, nonce=nonce)
"#,
    );
}

#[test]
fn hardcoded_ip_address() {
    example(
        "hardcoded-ip-address",
        r#"
SERVER = "10.20.30.40"  # want "the IP address `10.20.30.40` is written in the source"
LOCAL = "127.0.0.1"
ANY = "0.0.0.0"
DOC = "192.0.2.10"
VERSION = "1.2.3.4.5"
DATE = "2024.01.02.03"
"#,
    );
}

#[test]
fn ssh_unknown_host_accepted() {
    example(
        "ssh-unknown-host-accepted",
        r#"
import paramiko

client = paramiko.SSHClient()
client.set_missing_host_key_policy(paramiko.AutoAddPolicy())  # want "`AutoAddPolicy` trusts the key of any server"
client.set_missing_host_key_policy(paramiko.WarningPolicy)  # want "`WarningPolicy` trusts the key"
client.set_missing_host_key_policy(paramiko.RejectPolicy())
"#,
    );
}

#[test]
fn mark_safe_formatted() {
    example(
        "mark-safe-formatted",
        r#"
from django.utils.safestring import mark_safe


def link(url, name):
    a = mark_safe(f"<a href='{url}'>{name}</a>")  # want "this string is built by formatting"
    b = mark_safe("<b>%s</b>" % name)  # want "this string is built by formatting"
    c = mark_safe("<br>")
    return a, b, c
"#,
    );
}

#[test]
fn django_debug_setting() {
    let pack = tx0_python_rules::pack_with(Vec::new());
    let rule = common::rule("django-debug-setting");
    let check = |path: &str, text: &str| -> Vec<String> {
        let effective = tx0_config::Effective {
            rule: rule.info().id.clone(),
            level: tx0_config::Level::Warning,
            params: std::collections::BTreeMap::new(),
            because: Vec::new(),
        };
        let today = tx0_diagnostics::suppress::Date { year: 2026, month: 1, day: 1 };
        tx0_rule::check_file(&pack, &[(rule.as_ref(), &effective)], path, text, today)
            .findings
            .into_iter()
            .map(|f| f.message)
            .collect()
    };
    let text = "DEBUG = True\nALLOWED_HOSTS = [\"*\"]\n";
    assert_eq!(
        check("site/settings.py", text),
        [
            "`DEBUG = True` shows source code and settings on error pages",
            "`ALLOWED_HOSTS` accepts every host name"
        ]
    );
    assert_eq!(check("site/settings/production.py", "DEBUG = True\n").len(), 1);
    assert!(check("site/settings/dev.py", text).is_empty());
    assert!(check("site/views.py", text).is_empty());
    assert!(check("site/settings.py", "DEBUG = False\nALLOWED_HOSTS = [\"example.com\"]\n").is_empty());
}

#[test]
fn django_debug_setting_example() {
    example_at(
        "django-debug-setting",
        "site/settings.py",
        r#"
DEBUG = True  # want "`DEBUG = True` shows source code and settings on error pages"
ALLOWED_HOSTS = ["example.com"]
TIME_ZONE = "UTC"
"#,
    );
}

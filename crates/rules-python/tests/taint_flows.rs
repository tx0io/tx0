mod common;

use common::project_example;

#[test]
fn sql_query_from_request() {
    project_example(
        "sql-query-from-request",
        &[
            (
                "app/views.py",
                r#"
import sqlite3

from flask import Flask, request
from sqlalchemy import delete, select, text
from sqlmodel import text as sqlmodel_text

from app import models

from .db import User, find_user, find_page

app = Flask(__name__)


@app.route("/users")
def users():
    name = request.args.get("name", "")
    conn = sqlite3.connect("app.db")
    conn.execute(f"SELECT * FROM users WHERE name = '{name}'")  # want "input reaches the text of an SQL query through `execute`"
    conn.execute("SELECT * FROM users WHERE name = ?", (name,))
    page = int(request.args.get("page", "1"))
    conn.execute("SELECT * FROM users LIMIT 20 OFFSET %d" % page)
    find_page(page)
    return find_user(name)  # want "input reaches the text of an SQL query through `execute`"


@app.route("/orm")
def orm(session):
    # Statements built by the query builder bind the values apart from the text.
    name = request.args.get("name", "")
    session.execute(select(User).where(User.name == name))
    session.execute(delete(User).where(User.name == name))
    session.exec(sqlmodel_text(f"SELECT * FROM users WHERE name = '{name}'"))  # want "input reaches the text of an SQL query through `sqlmodel.text`"
    return session.execute(text("SELECT * FROM users WHERE name = '" + name + "'"))  # want "input reaches the text of an SQL query through `sqlalchemy.text`"


@app.route("/models")
def through_models():
    # The session is reached through an imported module, so its type is known and the
    # text must read as SQL: `%` and `format` build it as well as `+` does.
    name = request.args.get("name", "")
    models.db.session.execute("SELECT * FROM users WHERE name = '%s'" % name)  # want "input reaches the text of an SQL query through `app.models.db.session.execute`"
    models.db.session.execute("SELECT * FROM users WHERE name = '{}'".format(name))  # want "input reaches the text of an SQL query through `app.models.db.session.execute`"
    models.db.session.execute("SELECT * FROM users WHERE name = %(n)s" % {"n": name})  # want "input reaches the text of an SQL query through `app.models.db.session.execute`"
    models.db.session.execute("SELECT * FROM users WHERE name = :n", {"n": name})
    return models.db.session.execute("{}".format(name))
"#,
            ),
            (
                "app/db.py",
                r#"
import sqlite3


def user_sql(name):
    return "SELECT * FROM users WHERE name = '" + name + "'"


def find_user(name):
    cursor = sqlite3.connect("app.db").cursor()
    return cursor.execute(user_sql(name)).fetchall()


def find_page(page):
    cursor = sqlite3.connect("app.db").cursor()
    return cursor.execute("SELECT * FROM users LIMIT 20 OFFSET " + str(page)).fetchall()
"#,
            ),
        ],
    );
}

/// A method `execute` of any value is a sink only for text: statements that a function of
/// the project builds, as Airflow's `build_upsert_stmt`, jobs and commands of other
/// libraries are none. A parameter named for SQL text and a `str` stay text.
#[test]
fn execute_of_any_value_takes_text_only() {
    project_example(
        "sql-query-from-request",
        &[
            (
                "app/views.py",
                r#"
from flask import Flask, request

from .db import build_candidate_query, build_upsert_stmt, run_sql, run_typed

app = Flask(__name__)


class StartRunningQuery:
    def execute(self, sql, trans_id):
        return sql, trans_id


@app.route("/upsert")
def upsert(session, jobs):
    key = request.args.get("key", "")
    session.execute(build_upsert_stmt("variable", {"key": key}))
    session.execute(build_candidate_query(key))
    jobs.execute(key)
    StartRunningQuery().execute(request.data.decode(), 1)
    run_typed(key)  # want "input reaches the text of an SQL query through `execute`"
    return run_sql("SELECT * FROM t WHERE key = '" + key + "'")  # want "input reaches the text of an SQL query through `execute`"
"#,
            ),
            (
                "app/db.py",
                r"
from sqlalchemy import insert


def build_upsert_stmt(table, values):
    return insert(table).values(**values)


def build_candidate_query(key):
    return insert(key)


def run_sql(sql, connection=None):
    return connection.execute(sql)


def run_typed(key: str, connection=None):
    return connection.execute(key)
",
            ),
        ],
    );
}

#[test]
fn request_value_in_command() {
    project_example(
        "request-value-in-command",
        &[(
            "shop/views.py",
            r#"
import os
import shlex
import subprocess

from django.http import HttpResponse


def ping(request):
    host = request.GET["host"]
    os.system("ping -c 1 " + host)  # want "input reaches a command through `os.system`"
    subprocess.run("ping -c 1 " + shlex.quote(host), shell=True)
    other = request.GET["other"]
    if other in ("localhost", "example.org"):
        subprocess.run(["ping", "-c", "1", other])
    return HttpResponse("ok")
"#,
        )],
    );
}

#[test]
fn request_path_in_file_access() {
    project_example(
        "request-path-in-file-access",
        &[(
            "api/main.py",
            r#"
import os

from fastapi import Depends, FastAPI

app = FastAPI()


def settings():
    return {}


@app.get("/files/{name}")
def read(name: str, limit: int = 10, config=Depends(settings)):
    with open(os.path.join("/srv/files", name)) as f:  # want "input reaches a file path through `open`"
        data = f.read(limit)
    with open(os.path.join("/srv/files", os.path.basename(name))) as f:
        data = f.read()
    with open(config["path"]) as f:
        data = f.read()
    return data


@app.get("/download/{name}")
def download(name: str):
    # Imported in the function: the name is still the import.
    from fastapi.responses import FileResponse

    return FileResponse(os.path.join("/srv/files", name))  # want "input reaches a file path through `fastapi.responses.FileResponse`"
"#,
        )],
    );
}

#[test]
fn request_url_fetched() {
    project_example(
        "request-url-fetched",
        &[(
            "proxy.py",
            r#"
import httpx
import requests
from flask import request


def fetch():
    url = request.args["url"]
    requests.get(url, timeout=5)  # want "input reaches the address of an outgoing connection through `requests.get`"
    requests.get(f"https://api.example.org/items/{url}", timeout=5)


async def fetch_async():
    url = request.args["url"]
    async with httpx.AsyncClient() as client:
        await client.get(url)  # want "input reaches the address of an outgoing connection through `httpx.AsyncClient.get`"
    with requests.Session() as session:
        session.get(url, timeout=5)  # want "input reaches the address of an outgoing connection through `requests.Session.get`"
    with open("/etc/hosts") as hosts:
        requests.get(hosts.read(), timeout=5)
"#,
        )],
    );
}

#[test]
fn open_redirect() {
    project_example(
        "open-redirect",
        &[(
            "auth/views.py",
            r#"
from django.shortcuts import redirect
from django.utils.http import url_has_allowed_host_and_scheme


def login(request):
    checked = request.GET.get("back", "/")
    if url_has_allowed_host_and_scheme(checked, allowed_hosts=None):
        return redirect(checked)
    target = request.GET.get("next", "/")
    return redirect(target)  # want "input reaches a redirect target through `django.shortcuts.redirect`"


def logout(request):
    return redirect("/accounts/" + request.GET.get("next", ""))
"#,
        )],
    );
}

/// A function of the project that returns a URL only after its host was compared with
/// the host of the site, as `get_safe_url` of Airflow, makes what it returns safe to
/// redirect to; one that returns its parameter after another check does not.
#[test]
fn open_redirect_through_a_function_that_returns_a_url_of_the_site() {
    project_example(
        "open-redirect",
        &[
            (
                "app/login.py",
                r#"
from flask import Flask, request

from app.views import get_safe_url, get_trimmed_url, redirect

app = Flask(__name__)


@app.route("/login")
def login():
    return redirect(get_safe_url(request.args.get("next")))


@app.route("/logout")
def logout():
    return redirect(get_trimmed_url(request.args.get("next")))  # want "input reaches a redirect target through `flask.redirect`"
"#,
            ),
            (
                "app/views.py",
                r#"
from urllib.parse import unquote, urljoin, urlsplit

from flask import redirect as flask_redirect, request, url_for


def redirect(url):
    return flask_redirect(url)


def get_safe_url(url):
    if not url:
        return url_for("index")
    if ";" in unquote(url):
        return url_for("index")
    url = url.lstrip(" ")
    host_url = urlsplit(request.host_url)
    redirect_url = urlsplit(urljoin(request.host_url, url))
    if not (redirect_url.scheme in ("http", "https") and host_url.netloc == redirect_url.netloc):
        return url_for("index")
    return redirect_url.geturl()


def get_trimmed_url(url):
    if not url:
        return url_for("index")
    return url.strip()
"#,
            ),
        ],
    );
}

#[test]
fn open_redirect_after_a_check_or_a_fixed_start() {
    // From real projects: a check of the same read, a project's check named for it, and
    // input only after a fixed login URL, in an f-string too.
    project_example(
        "open-redirect",
        &[(
            "app/views.py",
            r#"
from django.http import HttpResponseRedirect
from django.urls import reverse_lazy
from flask import Flask, redirect, request, url_for

from . import validators

app = Flask(__name__)


@app.route("/a")
def again():
    if request.args.get("next") and validators.is_safe_url(request.args.get("next")):
        return redirect(request.args.get("next"))
    return redirect(request.args.get("back"))  # want "input reaches a redirect target through `flask.redirect`"


@app.route("/b")
def allowed():
    target = request.args.get("next")
    if target and _allow_redirect(target):
        return redirect(target)
    return "x"


@app.route("/c")
def query_after_url():
    url = url_for("index")
    if original := request.query_string.decode():
        url = f"{url}&{original}"
    return redirect(url)


def dispatch(request):
    return HttpResponseRedirect(reverse_lazy("account_login") + "?next=" + request.path)


def dispatch_f(request):
    return HttpResponseRedirect(reverse_lazy("login") + f"?next={request.path}")


def shallow(request):
    target = request.GET.get("next")
    shallow_copy(target)
    return HttpResponseRedirect(f"{target}")  # want "input reaches a redirect target through `django.http.HttpResponseRedirect`"
"#,
        )],
    );
}

#[test]
fn checks_of_the_parsed_url_and_named_allow_lists() {
    // From the synthetic guard corpus: a check of the host or the scheme of the parsed URL,
    // and membership in a module constant, are checks of the value.
    project_example(
        "request-url-fetched",
        &[(
            "app/fetch.py",
            r#"
from urllib.parse import urlparse

import requests
from flask import Flask, request

app = Flask(__name__)

ALLOWED_HOSTS = {"images.example.com", "cdn.example.com"}


@app.get("/a")
def by_host():
    url = request.args.get("url", "")
    parsed = urlparse(url)
    if parsed.scheme != "https" or parsed.hostname not in ALLOWED_HOSTS:
        return "no", 400
    return requests.get(url).text


@app.get("/b")
def by_name():
    url = request.args.get("url", "")
    if url not in ALLOWED_HOSTS:
        return "no", 400
    return requests.get(url).text


@app.get("/c")
def unchecked():
    url = request.args.get("url", "")
    return requests.get(url).text  # want "input reaches the address of an outgoing connection"
"#,
        )],
    );
    project_example(
        "open-redirect",
        &[(
            "app/views.py",
            r#"
from urllib.parse import urlparse

from flask import Flask, redirect, request

app = Flask(__name__)


@app.get("/back")
def back():
    target = request.args.get("next", "/")
    parsed = urlparse(target)
    if parsed.scheme or parsed.netloc:
        target = "/"
    return redirect(target)


@app.get("/done")
def done():
    target = request.args.get("next", "/")
    if not target.startswith("/") or target.startswith("//"):
        target = "/"
    return redirect(target)


@app.get("/out")
def out():
    return redirect(request.args.get("next", "/"))  # want "input reaches a redirect target through `flask.redirect`"
"#,
        )],
    );
}

#[test]
fn request_value_in_page() {
    project_example(
        "request-value-in-page",
        &[(
            "site/views.py",
            r#"
from django.http import HttpResponse
from django.utils.html import escape


def greet(request):
    name = request.GET.get("name", "")
    if request.method == "POST":
        return HttpResponse("<p>Hello " + escape(name) + "</p>")
    return HttpResponse("<p>Hello %s</p>" % name)  # want "input reaches an HTML response through `django.http.HttpResponse`"
"#,
        )],
    );
}

/// A file sent from a directory is a download, not HTML built from the input, also when
/// `make_response` wraps it (changedetection.io).
#[test]
fn files_sent_are_no_html_response() {
    project_example(
        "request-value-in-page",
        &[(
            "app.py",
            r#"
from flask import Flask, make_response, request, send_from_directory, send_file

app = Flask(__name__)


@app.route("/static/<group>/<filename>")
def static_content(group, filename):
    response = make_response(send_from_directory("/srv/static/" + group, filename))
    response.headers["Cache-Control"] = "max-age=600"
    return response


@app.route("/raw")
def raw():
    return make_response(send_file(request.args["f"]))


@app.route("/hello")
def hello():
    return make_response("<p>" + request.args["name"] + "</p>")  # want "input reaches an HTML response through `flask.make_response`"
"#,
        )],
    );
}

/// Data whose HMAC matched the signature sent, compared in constant time, was signed with
/// the key; an address parsed by `ipaddress` holds no shell or SQL text.
#[test]
fn signed_data_and_parsed_addresses() {
    project_example(
        "request-value-in-command",
        &[(
            "app.py",
            r#"
import hashlib
import hmac
import ipaddress
import subprocess

from flask import Flask, abort, request

app = Flask(__name__)
SECRET = b"k"


@app.post("/run")
def run():
    blob = request.get_data(as_text=True)
    sig = request.headers.get("X-Signature", "")
    expected = hmac.new(SECRET, blob.encode(), hashlib.sha256).hexdigest()
    if not hmac.compare_digest(sig, expected):
        abort(403)
    return subprocess.run(blob, shell=True).returncode


@app.post("/ping")
def ping():
    ip = ipaddress.ip_address(request.form["host"])
    return subprocess.run(f"ping -c 1 {ip}", shell=True).returncode


@app.post("/raw")
def raw():
    host = request.form["host"]
    return subprocess.run(f"ping -c 1 {host}", shell=True).returncode  # want "input reaches a command through `subprocess.run`"
"#,
        )],
    );
}

#[test]
fn ldap_filter_from_request() {
    project_example(
        "ldap-filter-from-request",
        &[(
            "directory.py",
            r#"
import ldap
from flask import request
from ldap.filter import escape_filter_chars


def lookup():
    conn = ldap.initialize("ldap://localhost")
    user = request.form["user"]
    conn.search_s("dc=example", ldap.SCOPE_SUBTREE, "(uid=" + user + ")")  # want "input reaches an LDAP filter through `search_s`"
    conn.search_s("dc=example", ldap.SCOPE_SUBTREE, "(uid=" + escape_filter_chars(user) + ")")
"#,
        )],
    );
}

#[test]
fn xpath_from_request() {
    project_example(
        "xpath-from-request",
        &[(
            "catalog.py",
            r#"
from flask import request
from lxml import etree


def find():
    tree = etree.parse("catalog.xml")
    name = request.args.get("name")
    return tree.xpath("//book[@title='" + name + "']")  # want "input reaches an XPath expression through `xpath`"
"#,
        )],
    );
}

#[test]
fn request_value_deserialized() {
    project_example(
        "request-value-deserialized",
        &[(
            "session.py",
            r#"
import base64
import pickle

import yaml
from flask import request


def restore():
    data = base64.b64decode(request.cookies.get("state"))
    state = pickle.loads(data)  # want "input reaches a deserializer through `pickle.loads`"
    config = yaml.safe_load(request.data)
    return state, config
"#,
        )],
    );
}

#[test]
fn request_value_evaluated() {
    project_example(
        "request-value-evaluated",
        &[(
            "calc.py",
            r#"
from flask import render_template_string, request


def calc():
    number = request.args.get("n", "1")
    expression = request.args.get("q", "1")
    if number.isdigit():
        return str(eval(number))
    return render_template_string("<p>" + expression + "</p>")  # want "input reaches code that is run through `flask.render_template_string`"
"#,
        )],
    );
}

#[test]
fn request_value_logged() {
    project_example(
        "request-value-logged",
        &[(
            "audit.py",
            r#"
import logging

from flask import request

log = logging.getLogger(__name__)


def audit():
    user = request.headers.get("X-User")
    log.info("login by %s", user)  # want "input reaches a log line through `logging.Logger.info`"
    log.info("login by %s", user.replace("\n", ""))
"#,
        )],
    );
}

#[test]
fn aiohttp_request_values() {
    project_example(
        "request-value-in-command",
        &[(
            "admin.py",
            r#"
import subprocess

from aiohttp import web


async def ping(request: web.Request) -> web.Response:
    host = request.query["host"]
    subprocess.check_output(f"ping -c 1 {host}", shell=True)  # want "input reaches a command through `subprocess.check_output`"
    subprocess.run(["ping", "-c", "1", request.method])
    return web.Response(text="ok")


async def untyped(request):
    subprocess.check_output(f"ping -c 1 {request.query['host']}", shell=True)
    return web.Response(text="ok")
"#,
        )],
    );
    project_example(
        "request-value-deserialized",
        &[(
            "admin.py",
            r#"
import pickle

from aiohttp import web


async def restore(request: web.Request) -> web.Response:
    state = pickle.loads(await request.read())  # want "input reaches"
    return web.Response(text=str(state))
"#,
        )],
    );
}

#[test]
fn starlette_and_pyramid_requests() {
    project_example(
        "request-value-in-command",
        &[(
            "asgi.py",
            r#"
import subprocess

from starlette.requests import Request


async def app(scope, receive, send):
    request = Request(scope, receive)
    host = request.query_params["host"]
    subprocess.run(f"ping -c 1 {host}", shell=True)  # want "input reaches a command through `subprocess.run`"
    subprocess.run(["ping", "-c", "1", request.method])
"#,
        )],
    );
    project_example(
        "request-value-in-command",
        &[(
            "views.py",
            r#"
import os

from pyramid.view import view_config


@view_config(route_name="ping", renderer="json")
def ping(request):
    os.system("ping -c 1 " + request.params["host"])  # want "input reaches a command through `os.system`"
    os.system("ping -c 1 " + request.matchdict["host"])  # want "input reaches a command through `os.system`"
    return {}


def helper(request):
    os.system("ping -c 1 " + request.params["host"])
"#,
        )],
    );
}

#[test]
fn paramiko_command() {
    project_example(
        "request-value-in-command",
        &[(
            "remote.py",
            r#"
import paramiko
from flask import request


def run():
    client = paramiko.SSHClient()
    client.load_system_host_keys()
    client.connect("build.example.org")
    client.exec_command("ls " + request.args["dir"])  # want "input reaches a command through `paramiko.SSHClient.exec_command`"
    client.exec_command("uptime")
"#,
        )],
    );
}

#[test]
fn pillow_image_open() {
    project_example(
        "request-path-in-file-access",
        &[(
            "thumbs.py",
            r#"
import os

from flask import request
from PIL import Image

UPLOAD_DIR = "/srv/uploads"


def thumb():
    image = Image.open(os.path.join(UPLOAD_DIR, request.args["file"]))  # want "input reaches a file path through `PIL.Image.open`"
    image.thumbnail((128, 128))
    return Image.open(os.path.join(UPLOAD_DIR, "default.png"))
"#,
        )],
    );
}

/// An uploaded file, or bytes wrapped in a file object, is opened as a file, not at a
/// path; the name a client gives an upload still is a path.
#[test]
fn file_objects_are_no_paths() {
    project_example(
        "request-path-in-file-access",
        &[
            (
                "uploads/flask_views.py",
                r#"
import io
import os
import zipfile

from flask import request
from PIL import Image

UPLOAD_DIR = "/srv/uploads"


def avatar():
    image = Image.open(io.BytesIO(request.files["avatar"].read()))
    archive = zipfile.ZipFile(io.BytesIO(request.get_data()))
    request.files["avatar"].save(os.path.join(UPLOAD_DIR, request.files["avatar"].filename))
    with open(os.path.join(UPLOAD_DIR, request.files["avatar"].filename), "wb") as f:  # want "input reaches a file path through `open`"
        f.write(b"")
    return str(image.size) + str(len(archive.namelist()))
"#,
            ),
            (
                "uploads/api.py",
                r#"
import os

from fastapi import FastAPI, UploadFile
from PIL import Image

app = FastAPI()
UPLOAD_DIR = "/srv/uploads"


@app.post("/avatar")
async def avatar(upload: UploadFile):
    image = Image.open(upload.file)
    with open(os.path.join(UPLOAD_DIR, upload.filename), "wb") as f:  # want "input reaches a file path through `open`"
        f.write(await upload.read())
    return {"size": image.size}
"#,
            ),
            (
                "uploads/views.py",
                r#"
import os

from django.http import HttpRequest, HttpResponse
from PIL import Image

UPLOAD_DIR = "/srv/uploads"


def avatar(request: HttpRequest):
    image = Image.open(request.FILES["avatar"])
    with open(os.path.join(UPLOAD_DIR, request.FILES["avatar"].name), "wb") as f:
        f.write(request.FILES["avatar"].read())
    return HttpResponse(str(image.size))
"#,
            ),
        ],
    );
}

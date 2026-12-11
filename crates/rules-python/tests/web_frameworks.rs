mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn route_decorator_not_outermost() {
    example(
        "route-decorator-not-outermost",
        r#"
from flask import Flask
from django.dispatch import receiver

app = Flask(__name__)

@login_required  # want "this decorator sits above the registration"
@app.route("/admin")
def admin():
    return "secret"

@app.route("/a")
@app.route("/b")
@login_required
def both():
    return "ok"

@cache  # want "this decorator sits above the registration"
@receiver(post_save, sender=User)
def on_save(sender, **kwargs):
    pass

@other
@helper
def plain():
    pass
"#,
    );
}

#[test]
fn hardcoded_flask_secret() {
    example(
        "hardcoded-flask-secret",
        r#"
import os
from flask import Flask

app = Flask(__name__)
app.secret_key = "s3cr3t"  # want "the session signing key is written in the source"
app.config["SECRET_KEY"] = "dev-key"  # want "the session signing key"
app.config.update(SECRET_KEY="abc")  # want "the session signing key"
app.config["SECRET_KEY"] = os.environ["SECRET_KEY"]
app.secret_key = ""
"#,
    );
}

#[test]
fn hardcoded_jwt_secret() {
    example(
        "hardcoded-jwt-secret",
        r#"
import jwt

def issue(payload, key):
    a = jwt.encode(payload, "secret", algorithm="HS256")  # want "the token key is written in the source"
    b = jwt.decode(a, key="secret", algorithms=["HS256"])  # want "the token key is written"
    c = jwt.encode(payload, key, algorithm="HS256")
    return a, b, c
"#,
    );
}

#[test]
fn error_page_sent_as_ok() {
    example(
        "error-page-sent-as-ok",
        r#"
from flask import Flask, render_template

app = Flask(__name__)

@app.errorhandler(404)
def missing(error):
    return render_template("404.html")  # want "this error response goes out with status 200"

@app.errorhandler(500)
def broken(error):
    return render_template("500.html"), 500

@app.errorhandler(HTTPException)
def http(error):
    return error
"#,
    );
}

#[test]
fn query_args_in_post_route() {
    example(
        "query-args-in-post-route",
        r#"
from flask import Flask, request

app = Flask(__name__)

@app.route("/items", methods=["POST"])
def create():
    name = request.args.get("name")  # want "this write-only route reads the query string"
    return name

@app.route("/items", methods=["GET", "POST"])
def both():
    return request.args.get("q")
"#,
    );
}

#[test]
fn request_header_subscript() {
    example(
        "request-header-subscript",
        r#"
from flask import request

def token():
    a = request.headers["X-Token"]  # want "a missing header makes this lookup fail"
    b = request.headers.get("X-Token")
    c = request.META["HTTP_HOST"]  # want "a missing header"
    return a, b, c
"#,
    );
}

#[test]
fn preprocess_result_ignored() {
    example(
        "preprocess-result-ignored",
        r#"
import flask

def dispatch(app, view):
    app.preprocess_request()  # want "a response returned by a `before_request` handler is dropped"
    early = app.preprocess_request()
    if early is not None:
        return early
    return view()
"#,
    );
}

#[test]
fn send_file_without_name() {
    example(
        "send-file-without-name",
        r#"
import io
from flask import send_file

def download(data):
    a = send_file(io.BytesIO(data))  # want "an in-memory file has no name to take the content type from"
    b = send_file(io.BytesIO(data), mimetype="text/csv")
    c = send_file("report.pdf")
    return a, b, c
"#,
    );
}

#[test]
fn route_mixes_safe_and_unsafe_methods() {
    example(
        "route-mixes-safe-and-unsafe-methods",
        r#"
from flask import Flask
from django.views.decorators.http import require_http_methods

app = Flask(__name__)

@app.route("/x", methods=["GET", "POST"])  # want "this view answers both reading and writing methods"
def x():
    return ""

@app.route("/y", methods=["POST"])
def y():
    return ""

@require_http_methods(["GET", "DELETE"])  # want "this view answers both"
def z(request):
    return ""
"#,
    );
}

#[test]
fn json_response_non_dict() {
    example(
        "json-response-non-dict",
        r#"
from django.http import JsonResponse

def items(request):
    a = JsonResponse([1, 2, 3])  # want "`JsonResponse` refuses data that is not a dict"
    b = JsonResponse([1, 2, 3], safe=False)
    c = JsonResponse({"items": [1, 2]})
    return a, b, c
"#,
    );
}

#[test]
fn uvicorn_reload_app_object() {
    example(
        "uvicorn-reload-app-object",
        r#"
import uvicorn
from fastapi import FastAPI

app = FastAPI()

if __name__ == "__main__":
    uvicorn.run(app, reload=True)  # want "uvicorn needs the app as an import string"
    uvicorn.run(app, workers=4)  # want "uvicorn needs the app"
    uvicorn.run("main:app", reload=True)
    uvicorn.run(app, port=8000)
"#,
    );
}

#[test]
fn no_content_with_body() {
    example(
        "no-content-with-body",
        r#"
from fastapi import FastAPI, status

app = FastAPI()

@app.delete("/items/{item_id}", status_code=204)
def delete(item_id: int):
    remove(item_id)
    return {"deleted": item_id}  # want "a route with status 204 must not return a body"

@app.delete("/other/{item_id}", status_code=status.HTTP_204_NO_CONTENT)
def other(item_id: int):
    remove(item_id)
    return None
"#,
    );
}

#[test]
fn router_included_before_routes() {
    example(
        "router-included-before-routes",
        r#"
from fastapi import APIRouter, FastAPI

app = FastAPI()
router = APIRouter()
child = APIRouter()

app.include_router(router)

@router.get("/late")  # want "this router was already included, so this route is not served"
def late():
    return {}

router.include_router(child)  # want "this router was already included"
"#,
    );
}

#[test]
fn testclient_data_for_body() {
    example(
        "testclient-data-for-body",
        r#"
from fastapi.testclient import TestClient

def test_upload(client: TestClient):
    a = client.post("/raw", data=b"bytes")  # want "raw bytes or text go in `content=`"
    b = client.post("/raw", content=b"bytes")
    c = client.post("/form", data={"a": "1"})
    return a, b, c
"#,
    );
}

#[test]
fn redundant_response_model() {
    example(
        "redundant-response-model",
        r#"
from fastapi import FastAPI

app = FastAPI()

@app.get("/user", response_model=User)  # want "the return annotation already gives this response model"
def user() -> User:
    return load()

@app.get("/public", response_model=PublicUser)
def public() -> User:
    return load()
"#,
    );
}

#[test]
fn dependency_without_annotated() {
    example(
        "dependency-without-annotated",
        r#"
from typing import Annotated
from fastapi import Depends, FastAPI, Query

app = FastAPI()

@app.get("/items")
def items(q: str = Query(None)):  # want "FastAPI markers read better inside `Annotated[...]`"
    return []

@app.get("/db")
def with_db(db=Depends(get_db)):  # want "FastAPI markers read better"
    return []

@app.get("/other")
def other(q: Annotated[str | None, Query()] = None, db: Annotated[Session, Depends(get_db)] = None):
    return []
"#,
    );
}

#[test]
fn route_parameter_not_taken() {
    example(
        "route-parameter-not-taken",
        r#"
from flask import Flask

app = Flask(__name__)

@app.route("/users/<int:user_id>/posts/<slug>")  # want "the path names `slug`, but the handler takes no such parameter"
def post(user_id):
    return ""

@app.route("/users/<int:user_id>")
def user(user_id):
    return ""

@app.route("/any/<path:rest>")
def anything(**kwargs):
    return ""
"#,
    );
    example(
        "route-parameter-not-taken",
        r#"
from fastapi import FastAPI

app = FastAPI()

@app.get("/items/{item_id}")  # want "the path names `item_id`"
def item(id: int):
    return {}

@app.get("/files/{file_path:path}")
def files(file_path: str):
    return {}
"#,
    );
}

#[test]
fn router_prefix_at_include() {
    example(
        "router-prefix-at-include",
        r#"
from fastapi import APIRouter, FastAPI

app = FastAPI()
users = APIRouter(prefix="/users")
items = APIRouter()
app.include_router(users)
app.include_router(items, prefix="/items")  # want "the prefix belongs to the `APIRouter(...)`"
"#,
    );
}

#[test]
fn cors_middleware_not_last() {
    example(
        "cors-middleware-not-last",
        r#"
from fastapi import FastAPI
from fastapi.middleware.cors import CORSMiddleware

app = FastAPI()
app.add_middleware(CORSMiddleware, allow_origins=["https://example.com"])  # want "middleware added after CORS runs outside it"
app.add_middleware(AuthMiddleware)
"#,
    );
    example(
        "cors-middleware-not-last",
        r#"
from fastapi import FastAPI
from fastapi.middleware.cors import CORSMiddleware

app = FastAPI()
app.add_middleware(AuthMiddleware)
app.add_middleware(CORSMiddleware, allow_origins=["https://example.com"])
"#,
    );
}

#[test]
fn optional_field_without_default() {
    example(
        "optional-field-without-default",
        r#"
from typing import Optional
from pydantic import BaseModel

class User(BaseModel):
    name: str
    nickname: Optional[str]  # want "an optional annotation without `= None` still makes the field required"
    email: str | None  # want "an optional annotation"
    age: int | None = None

class Plain:
    nickname: Optional[str]
"#,
    );
}

#[test]
fn optional_field_without_default_under_pydantic_1() {
    // A project that pins Pydantic 1, where such a field defaults to None.
    let text = "from typing import Optional\nfrom pydantic import BaseModel\n\nclass User(BaseModel):\n    nickname: Optional[str]\n";
    let pack = tx0_python_rules::pack_with(Vec::new());
    let rule = tx0_python_rules::rules()
        .into_iter()
        .find(|r| r.info().id == "tx0/python:optional-field-without-default")
        .expect("rule exists");
    let count = |project: Option<&str>| {
        let setup = tx0_rule::testing::Setup { path: "a.py", project, ..Default::default() };
        tx0_rule::testing::run_as(&pack, rule.as_ref(), text, &setup).findings.len()
    };
    assert_eq!(count(Some("1")), 0);
    assert_eq!(count(Some("")), 1);
    assert_eq!(count(None), 1);
}

#[test]
fn unchecked_field_constraints() {
    example(
        "unchecked-field-constraints",
        r#"
from typing import Annotated
from pydantic import BaseModel, Field, SkipValidation

class M(BaseModel):
    a: Annotated[int, SkipValidation, Field(gt=0)]  # want "`SkipValidation` turns off the constraints"
    b: Annotated[int, SkipValidation, Field(description="x")]
    c: Annotated[int, Field(gt=0)]
"#,
    );
}

#[test]
fn pydantic_mangled_attribute() {
    example(
        "pydantic-mangled-attribute",
        r#"
from pydantic import BaseModel

class M(BaseModel):
    __token: str = ""  # want "two leading underscores make Python rename this attribute"
    _cache: dict = {}
    __slots__ = ()
"#,
    );
}

#[test]
fn validator_input_type_after() {
    example(
        "validator-input-type-after",
        r#"
from pydantic import BaseModel, field_validator

class M(BaseModel):
    x: int

    @field_validator("x", mode="after", json_schema_input_type=str)  # want "`json_schema_input_type` does not apply"
    @classmethod
    def a(cls, v):
        return v

    @field_validator("x", mode="before", json_schema_input_type=str)
    @classmethod
    def b(cls, v):
        return int(v)
"#,
    );
}

#[test]
fn validator_returns_nothing() {
    example(
        "validator-returns-nothing",
        r#"
from pydantic import BaseModel, field_validator

class M(BaseModel):
    x: int

    @field_validator("x")
    @classmethod
    def positive(cls, v):  # want "this validator returns nothing, so the field becomes `None`"
        if v < 0:
            raise ValueError("negative")

    @field_validator("x")
    @classmethod
    def ok(cls, v):
        if v < 0:
            raise ValueError("negative")
        return v
"#,
    );
}

#[test]
fn bs4_legacy_method() {
    example(
        "bs4-legacy-method",
        r#"
from bs4 import BeautifulSoup

def links(html):
    soup = BeautifulSoup(html, "html.parser")
    a = soup.findAll("a")  # want "`findAll` is a deprecated name of `find_all`"
    b = soup.find_all("a")
    c = soup.body.getText()  # want "`getText` is a deprecated name of `get_text`"
    return a, b, c
"#,
    );
    assert_eq!(
        fixed("bs4-legacy-method", "import bs4\nx = soup.findAll('a')\n"),
        ("import bs4\nx = soup.find_all('a')\n".to_owned(), vec![Applicability::Unsafe])
    );
}

#[test]
fn bs4_without_parser() {
    example(
        "bs4-without-parser",
        r#"
from bs4 import BeautifulSoup

def parse(html):
    a = BeautifulSoup(html)  # want "the parser is not named"
    b = BeautifulSoup(html, "html.parser")
    c = BeautifulSoup(html, features="lxml")
    return a, b, c
"#,
    );
}

#[test]
fn bs4_find_unchecked() {
    example(
        "bs4-find-unchecked",
        r#"
from bs4 import BeautifulSoup

def title(soup):
    a = soup.find("title").text  # want "this lookup gives `None` when nothing matches"
    b = soup.select_one("a.x")["href"]  # want "this lookup gives `None`"
    node = soup.find("title")
    c = node.text if node else ""
    return a, b, c
"#,
    );
}

#[test]
fn bs4_class_string_with_spaces() {
    example(
        "bs4-class-string-with-spaces",
        r#"
import bs4

def cards(soup):
    a = soup.find_all("div", class_="card active")  # want "several classes in one string match only that exact attribute text"
    b = soup.find_all("div", class_="card")
    return a, b
"#,
    );
}

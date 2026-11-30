mod common;

use common::{example, example_at};

#[test]
fn fastapi_debug() {
    example(
        "fastapi-debug",
        r#"
import os

from fastapi import FastAPI
from starlette.applications import Starlette

app = FastAPI(title="shop", debug=True)  # want "this `FastAPI` application sends the traceback of every error to the client"
admin = Starlette(debug=True, routes=[])  # want "this `Starlette` application sends the traceback of every error to the client"
quiet = FastAPI(debug=False)
configured = FastAPI(debug=os.environ.get("DEBUG") == "1")
plain = FastAPI()
"#,
    );
}

#[test]
fn fastapi_debug_in_tests() {
    example_at(
        "fastapi-debug",
        "tests/test_app.py",
        "
from starlette.applications import Starlette

app = Starlette(debug=True, routes=[])
",
    );
}

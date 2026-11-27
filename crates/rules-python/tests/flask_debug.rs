mod common;

use common::example;

#[test]
fn flask_debug() {
    example(
        "flask-debug",
        r#"
from flask import Flask

app = Flask(__name__)
other = make_app()

if __name__ == "__main__":
    app.run(debug=True)  # want "this Flask application runs in debug mode"
    app.run(debug=False)
    app.run()
    other.run(debug=True)
"#,
    );
}

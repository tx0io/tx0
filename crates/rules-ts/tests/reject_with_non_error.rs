mod common;

use common::example;

#[test]
fn reject_with_non_error() {
    example(
        "reject-with-non-error",
        r#"
function find(id: string) {
  if (id === "") {
    throw "empty id"; // want "this throws a value that is not an `Error`"
  }
  if (id === "x") {
    return Promise.reject({ code: 404 }); // want "this rejects a promise with a value that is not an `Error`"
  }
  return new Promise((resolve, reject) => {
    if (id === "y") {
      reject(`missing ${id}`); // want "this rejects a promise with a value that is not an `Error`"
    }
    reject(new Error("missing"));
    resolve(id);
  });
}
function fail(message: string) {
  throw new Error(message);
}
"#,
    );
}

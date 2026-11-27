mod common;

use common::example;

#[test]
fn unthrown_error() {
    example(
        "unthrown-error",
        r#"
import { ImportedError } from "./errors";

class AppError extends Error {}
class NotFound extends AppError {}
class Plain {}

function check(n: number, log: (e: unknown) => void) {
  if (n < 0) {
    new Error("negative"); // want "this `Error` is created but not thrown"
  }
  if (n === 0) {
    new NotFound(); // want "this `NotFound` is created but not thrown"
  }
  if (n === 1) {
    TypeError("no new"); // want "this `TypeError` is created but not thrown"
  }
  if (n === 2) {
    throw new RangeError("thrown");
  }
  const error = new Error("kept");
  log(new Error("passed on"));
  new ImportedError();
  new Plain();
  return error;
}

function shadowed(Error: new () => object) {
  new Error();
}
"#,
    );
}

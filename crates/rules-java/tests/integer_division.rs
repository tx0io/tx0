mod common;

use common::example;

#[test]
fn integer_division() {
    example(
        "integer-division",
        r#"
class Ratios {
  double ratio(int done, int total, long bytes, double scale) {
    double a = done / total; // want "`done / total` divides integers"
    float b = bytes / 1024; // want "`bytes / 1024` divides integers"
    scale = done / 3; // want "`done / 3` divides integers"
    double c = (double) (done / total); // want "`done / total` divides integers"
    double d = Math.ceil(done / total); // want "`done / total` divides integers"
    double e = (double) done / total;
    int f = done / total;
    double g = 10 / 2;
    double h = done / scale;
    return a + b + c + d + e + f + g + h + scale;
  }
}
"#,
    );
}

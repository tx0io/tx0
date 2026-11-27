mod common;

use common::example;

#[test]
fn any_origin_allowed() {
    example(
        "any-origin-allowed",
        r#"
class Cors {
  void headers(javax.servlet.http.HttpServletResponse response) {
    response.setHeader("Access-Control-Allow-Origin", "*"); // want "every web site may read these responses"
    response.setHeader("Access-Control-Allow-Origin", "https://example.com");
  }

  @CrossOrigin(origins = "*") // want "every web site may read these responses"
  void open() {}
}
"#,
    );
}

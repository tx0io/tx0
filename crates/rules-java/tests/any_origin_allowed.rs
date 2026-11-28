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

#[test]
fn any_origin_allowed_cors_any_origin() {
    example(
        "any-origin-allowed",
        r#"
import javax.servlet.http.HttpServletResponse;

class Web {
  void configure(Cors config, Registry registry, HttpServletResponse response) {
    config.addAllowedOrigin("*"); // want "every web site may read these responses"
    config.addAllowedOrigin("https://app.example.net");
    registry.addMapping("/api/**").allowedOrigins("*"); // want "every web site may read"
    response.setHeader("Access-Control-Allow-Origin", "*"); // want "every web site may read"
    response.setHeader("Cache-Control", "*");
    config.addAllowedOriginPattern("*"); // want "every web site may read"
    config.setAllowedOrigins(java.util.List.of("*")); // want "every web site may read"
  }

  @CrossOrigin(origins = "*") // want "every web site may read"
  void open() {}

  @CrossOrigin(originPatterns = "*") // want "every web site may read"
  void patterns() {}

  @CrossOrigin(origins = "https://app.example.net")
  void closed() {}
}
"#,
    );
}

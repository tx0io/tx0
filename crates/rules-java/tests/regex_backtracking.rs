mod common;

use common::example;

#[test]
fn regex_exponential_backtracking() {
    example(
        "regex-exponential-backtracking",
        r#"
import java.util.regex.Pattern;

class Slow {
  boolean a(String s) { return s.matches("((a|a)*)?b"); } // want "exponential time on"
  boolean b(String s) { return s.matches("(a|a)*b"); }
  boolean c(String s) { return s.matches("(\\w+,)*"); }
  boolean d(String s) { return s.matches("((a|a)*+)?b"); }
}
"#,
    );
}

#[test]
fn regex_polynomial_backtracking() {
    example(
        "regex-polynomial-backtracking",
        r#"
import java.util.regex.Pattern;

class Slow {
  boolean a(String s) { return Pattern.compile("x\\s*\\s*$").matcher(s).find(); } // want "quadratic time"
  boolean b(String s) { return Pattern.compile("^\\s+$").matcher(s).find(); }
  boolean c(String s) { return s.matches("(a+)+b"); } // want "time"
}
"#,
    );
}

#[test]
fn regex_backtracking_on_input() {
    example(
        "regex-backtracking-on-input",
        r#"
import java.util.regex.Pattern;

class Controller {
  boolean a(@RequestParam String q) { return q.matches("((a|a)*)?b"); } // want "request input from `q`"
  boolean b(javax.servlet.http.HttpServletRequest request) {
    String name = request.getParameter("name");
    return name.matches("((a|a)*)?b"); // want "request input"
  }
  boolean c(String s) { return s.matches("((a|a)*)?b"); }
  boolean d(org.springframework.http.ResponseEntity<String> responseEntity) {
    return responseEntity.getHeaders().getFirst("X").matches("((a|a)*)?b");
  }
}
"#,
    );
}

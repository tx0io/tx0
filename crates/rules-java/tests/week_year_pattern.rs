mod common;

use common::example;

#[test]
fn week_year_pattern() {
    example(
        "week-year-pattern",
        r#"
import java.text.SimpleDateFormat;
import java.time.format.DateTimeFormatter;

class Formats {
  SimpleDateFormat a = new SimpleDateFormat("YYYY-MM-dd"); // want "`Y` in this pattern is the week-based year"
  SimpleDateFormat b = new SimpleDateFormat("yyyy-MM-dd");
  DateTimeFormatter c = DateTimeFormatter.ofPattern("dd.MM.YYYY HH:mm"); // want "`Y` in this pattern"
  DateTimeFormatter d = DateTimeFormatter.ofPattern("YYYY-'W'ww");
  SimpleDateFormat e = new SimpleDateFormat("'Year' yyyy, MM/dd");
}
"#,
    );
}

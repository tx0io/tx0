mod common;

use common::example;

#[test]
fn format_arguments() {
    example(
        "format-arguments",
        r#"
import java.util.Locale;

class Messages {
  String describe(String name, int count, Object[] all, Object any) {
    String a = String.format("%s has %d items", name); // want "the format asks for 2 arguments but gets 1"
    String b = String.format("%s", name, count); // want "the format uses 1 argument but gets 2"
    String c = String.format(Locale.ROOT, "%s and %s", name); // want "asks for 2 arguments but gets 1"
    String d = "%s: %d".formatted(name); // want "asks for 2 arguments but gets 1"
    System.out.printf("%d%n", count, count); // want "uses 1 argument but gets 2"
    String e = String.format("%i", count); // want "`%i` is not a format conversion"
    String f = String.format("%1$s %1$s %<s %n %%", name);
    String g = String.format("%s %s", all);
    String h = String.format("%s %s", any); // want "asks for 2 arguments but gets 1"
    String i = String.format("%-10s|%08.3f|%,d", name, 1.5, count);
    String j = String.format("%tY-%<tm", any);
    String k = String.format("100%%");
    return a + b + c + d + e + f + g + h + i + j + k;
  }
}
"#,
    );
}

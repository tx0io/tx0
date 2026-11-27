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

#[test]
fn format_arguments_escapes() {
    example(
        "format-arguments",
        r#"
class Escapes {
  void print(String name, int count) {
    System.out.printf("%s\t%s\n", name); // want "asks for 2 arguments but gets 1"
    System.err.format("\b\r\f\s\"\\%s\'", name, count); // want "uses 1 argument but gets 2"
    String a = String.format("\u0025s \uu0025s", name); // want "asks for 2 arguments but gets 1"
    String b = String.format("\45s \0%s \101", name); // want "asks for 2 arguments but gets 1"
    String c = String.format("\uD800%s %s", name);
  }
}
"#,
    );
}

#[test]
fn format_arguments_malformed_specifiers() {
    example(
        "format-arguments",
        r#"
class Specifiers {
  void print(String name, Object when) {
    String a = String.format("%0$s", name); // want "`%0$` is not a valid argument index"
    String b = String.format("%99999999999$s", name); // want "`%99999999999$` is not a valid argument index"
    String c = String.format("%-", name); // want "the format ends in an incomplete specifier `%-`"
    String d = String.format("%t", when); // want "the format ends in an incomplete date specifier"
    String e = String.format("%tq", when); // want "`%tq` is not a date conversion"
    String f = String.format("%<s", name); // want "`%<` refers to an argument before the first"
    String g = String.format("%2$s %1$s %2$s", name, name);
    String h = String.format("%3$s", name, name); // want "asks for 3 arguments but gets 2"
    String i = String.format("%Tm %s", when, name);
  }
}
"#,
    );
}

#[test]
fn format_arguments_only_known_calls() {
    example(
        "format-arguments",
        r#"
import java.io.PrintStream;
import java.util.Locale;

class Calls {
  void print(String name, String pattern, PrintStream out, Locale locale) {
    out.printf("%s %s", name);
    System.out.println("%s %s");
    String a = String.format(pattern, name);
    String b = String.format(Locale.ROOT, pattern, name);
    String c = String.format(locale, "%s %s", name);
    String d = String.format(Locale.GERMANY, "%s %s", name); // want "asks for 2 arguments but gets 1"
    String e = String.format(("%s %s"), name); // want "asks for 2 arguments but gets 1"
    String f = ("%s %s").formatted(name); // want "asks for 2 arguments but gets 1"
    String g = name.formatted(name);
    String h = String.valueOf("%s %s");
    String i = format("%s %s", name);
  }

  String format(String pattern, Object... args) {
    return pattern;
  }
}
"#,
    );
}

#[test]
fn format_arguments_skip_statements_the_parser_recovered_around() {
    let pack = tx0_java_rules::pack_with(Vec::new());
    let text = r#"
class Broken {
  void print(String name) {
    String a = String.format("%s %s", name); // want "asks for 2 arguments but gets 1"
    String b = String.format("%s %s %s", name, new Object() { ) });
  }
}
"#;
    tx0_rule::testing::check_example(&pack, common::rule("format-arguments").as_ref(), text);
}

#[test]
fn format_arguments_with_characters_beyond_ascii() {
    example(
        "format-arguments",
        r#"
class Unicode {
  void print(String name, Object when) {
    String a = String.format("é %s %s", name); // want "asks for 2 arguments but gets 1"
    String b = String.format("%tä", when); // want "`%tä` is not a date conversion"
    String c = String.format("%-ä", name); // want "`%-ä` is not a format conversion"
  }
}
"#,
    );
}

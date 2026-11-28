//! The checks across calls and files, on small projects.

use tx0_java_rules::{pack_with, rules};
use tx0_rule::Rule;
use tx0_rule::testing::check_project_example;

fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/java:{name}")).expect("rule exists")
}

fn project(name: &str, files: &[(&str, &str)]) {
    let rule = rule(name);
    check_project_example(&[pack_with(Vec::new())], rule.as_ref(), files);
}

#[test]
fn division_by_zero_across_calls() {
    project(
        "division-by-zero-across-calls",
        &[
            (
                "src/main/java/com/example/Stats.java",
                r"package com.example;

public class Stats {
    public static int average(int total, int count) {
        return total / count;
    }

    public static int checked(int total, int count) {
        if (count == 0) {
            return 0;
        }
        return total / count;
    }

    public static double ratio(double a, double b) {
        return a / b;
    }

    static int scaled(int total, int count) {
        return average(total, count) * 2;
    }

    static boolean disabled;

    static int buckets(int n) {
        if (disabled) {
            return 0;
        }
        return n / 10;
    }

    static int pow10(int n) {
        if (n > 2) {
            return 0;
        }
        return n == 1 ? 10 : 100;
    }

    static int scale(int v, int n) {
        return n > 2 ? v : v / pow10(n);
    }
}
",
            ),
            (
                "src/main/java/com/example/Report.java",
                r#"package com.example;

class Report {
    int report(int total) {
        int a = Stats.average(total, 0); // want "`Stats.average` divides by its second argument, which is 0 here"
        int b = Stats.checked(total, 0);
        int c = Stats.scaled(total, 0); // want "`Stats.scaled` divides by its second argument, which is 0 here"
        double d = Stats.ratio(1, 0);
        int e = Stats.average(total, 4);
        int n = Stats.buckets(total);
        int f = total / n; // want "`n` divides here, and `Stats.buckets` can return 0"
        return a + b + c + (int) d + e + f;
    }
}
"#,
            ),
        ],
    );
}

#[test]
fn index_out_of_bounds_across_calls() {
    project(
        "index-out-of-bounds-across-calls",
        &[(
            "src/main/java/com/example/Find.java",
            r#"package com.example;

class Find {
    private int index(String[] xs, String s) {
        for (int i = 0; i < xs.length; i++) {
            if (xs[i].equals(s)) {
                return i;
            }
        }
        return -1;
    }

    private int at(int[] xs, int i) {
        return xs[i];
    }

    int use(String[] names, int[] values) {
        int k = index(names, "x");
        String first = names[k]; // want "`k` is used as an index here, and `index` can return -1"
        int j = index(names, "y");
        if (j >= 0) {
            first = names[j];
        }
        String host = first.substring(0, first.indexOf(':')); // want "the result of `indexOf` is used as an index here, and it can be -1"
        int slash = first.indexOf('/');
        if (slash > 0) {
            host = first.substring(slash);
        }
        if (first.startsWith("java.")) {
            host = first.substring(0, first.lastIndexOf('.'));
        }
        while (first.lastIndexOf('.') >= 0) {
            first = first.substring(0, first.lastIndexOf('.'));
        }
        int at = first.lastIndexOf('@');
        String user = first.substring(at + 1);
        int a = at(values, values.length); // want "`at` indexes its first argument with its second, which is the length of the array here"
        int b = at(values, values.length - 1);
        int d = at(values, -1); // want "`at` uses its second argument as an index, and it is negative here"
        return a + b + d + first.length() + host.length() + user.length();
    }
}
"#,
        )],
    );
}

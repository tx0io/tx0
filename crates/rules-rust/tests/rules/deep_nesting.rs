use crate::common::example;

#[test]
fn deep_nesting() {
    example(
        "deep-nesting",
        r#"
fn deep(v: &[Vec<u8>]) {
    for row in v {
        for x in row {
            if *x > 0 {
                match x {
                    1 => {
                        while ok() {
                            if more() { // want "nested more than 5 levels deep"
                                g();
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

fn flat(x: u8) {
    if x == 1 {
        g();
    } else if x == 2 {
        g();
    } else if x == 3 {
        g();
    } else if x == 4 {
        g();
    } else if x == 5 {
        g();
    } else if x == 6 {
        g();
    }
}
"#,
    );
}

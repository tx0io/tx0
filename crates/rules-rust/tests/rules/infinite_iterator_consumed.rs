use crate::common::example;

#[test]
fn infinite_iterator_consumed() {
    example(
        "infinite-iterator-consumed",
        r#"
fn f(v: &[u8]) {
    let a: Vec<u32> = (0..).map(|x| x * 2).collect(); // want "`collect` consumes an iterator that never ends"
    let b = std::iter::repeat(1).count(); // want "`count`"
    let c: u32 = v.iter().map(|&x| u32::from(x)).cycle().sum(); // want "`sum`"
    let d: Vec<u32> = (0..).take(10).collect();
    let e: Vec<u32> = (0..10).collect();
    let g = (1..).zip(v).count();
}
"#,
    );
}

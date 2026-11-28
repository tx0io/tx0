use crate::common::example;

#[test]
fn lazy_iterator_dropped() {
    example(
        "lazy-iterator-dropped",
        r#"
fn f(items: &[u32], out: &mut Vec<u32>) {
    items.iter().map(|x| out.push(*x)); // want "the iterator from `map` is dropped without being consumed"
    items.iter().filter(|x| **x > 1).inspect(|x| log(x)); // want "the iterator from `inspect` is dropped"
    items.iter().for_each(|x| out.push(*x));
    let doubled: Vec<u32> = items.iter().map(|x| x * 2).collect();
    maybe.map(|x| x + 1);
}
"#,
    );
}

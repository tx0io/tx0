use crate::common::example;

#[test]
fn index_into_empty_vec() {
    example(
        "index-into-empty-vec",
        r#"
fn squares(n: usize) -> Vec<u64> {
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        out[i] = (i * i) as u64; // want "`out` is empty here, so indexing it panics"
    }
    out
}

fn first() -> u8 {
    let bytes: Vec<u8> = Vec::new();
    bytes[0] // want "`bytes` is empty here"
}

fn macro_made() {
    let mut v: Vec<i32> = vec![];
    v[2] = 1; // want "`v` is empty here"
}

fn sized(n: usize) -> Vec<u64> {
    let mut out = vec![0; n];
    out[0] = 1;
    let mut grown = Vec::with_capacity(n);
    grown.push(1);
    grown[0] = 2;
    out
}

fn pushed_in_loop(items: &[u32]) -> Vec<u32> {
    let mut seen = Vec::new();
    for (i, item) in items.iter().enumerate() {
        if i > 0 && seen[i - 1] == *item {
            continue;
        }
        seen.push(*item);
    }
    seen
}

fn closure(items: &[usize]) -> Vec<u32> {
    let mut out = Vec::new();
    let lookup = |i: usize| out[i];
    for item in items {
        out.push(*item as u32);
    }
    out
}

fn outer_loop(rows: &[Vec<usize>]) -> Vec<u32> {
    let mut seen = Vec::new();
    for row in rows {
        for i in row {
            if seen[*i] > 0 {
                continue;
            }
        }
        seen.push(1);
    }
    seen
}

fn range() -> usize {
    let empty: Vec<u8> = Vec::new();
    empty[..].len()
}
"#,
    );
}

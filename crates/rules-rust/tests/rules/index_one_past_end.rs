use crate::common::example;

#[test]
fn index_one_past_end() {
    example(
        "index-one-past-end",
        r#"
fn last(values: &[u32]) -> u32 {
    values[values.len()] // want "`values` is indexed at its length"
}

fn sum(values: &[u32]) -> u32 {
    let mut total = 0;
    for i in 0..=values.len() {
        total += values[i]; // want "`i` reaches `values.len()`, one past the last element"
    }
    total
}

fn fine(values: &[u32]) -> u32 {
    let mut total = values[values.len() - 1];
    for i in 0..values.len() {
        total += values[i];
    }
    for i in 0..=values.len() {
        if i == values.len() {
            break;
        }
        total += values[i];
    }
    total + values[..values.len()].len() as u32
}

fn growing(values: &mut Vec<u32>) {
    for i in 0..=values.len() {
        values.push(1);
        values[i] += 1;
    }
}

fn offset(points: &[u32], p: usize, k: usize, out: &mut Vec<u32>) {
    for i in 0..=points.len() {
        if i + p <= k {
            out.push(points[i]);
        }
    }
}

unsafe fn raw(values: &[u32], buffer: &mut Vec<u32>) -> u32 {
    let a = unsafe { *values.get_unchecked(values.len()) }; // want "`get_unchecked` accesses `values` at its length"
    let b = unsafe { *values.get_unchecked(values.len() - 1) };
    a + b
}

fn other(a: &[u32], b: &[u32]) -> u32 {
    a[b.len()]
}
"#,
    );
}

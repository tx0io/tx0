use crate::common::example;

#[test]
fn remove_front_in_loop() {
    example(
        "remove-front-in-loop",
        r#"
fn drain(mut queue: Vec<u32>) -> u32 {
    let mut total = 0;
    while !queue.is_empty() {
        total += queue.remove(0); // want "removing at the front of `queue` in a loop shifts every element"
    }
    total
}

fn prepend(items: &[u32]) -> Vec<u32> {
    let mut out = Vec::new();
    for item in items {
        out.insert(0, *item); // want "inserting at the front of `out` in a loop"
    }
    out
}

fn once(mut items: Vec<u32>) -> u32 {
    items.remove(0)
}

fn deque(mut queue: std::collections::VecDeque<u32>) -> u32 {
    let mut total = 0;
    while let Some(x) = queue.remove(0) {
        total += x;
    }
    total
}

fn back(mut items: Vec<u32>) {
    for _ in 0..3 {
        items.remove(items.len() - 1);
    }
}

fn map(map: &mut std::collections::HashMap<u32, u32>, set: &mut Set) {
    for k in 0..3 {
        map.insert(0, k);
        set.insert(0, k);
    }
}

fn per_row(rows: &mut [Row], limit: usize) {
    for row in rows.iter_mut() {
        let cells: &mut Vec<u32> = &mut row.cells;
        cells.insert(0, 0);
    }
    let mut recent: Vec<u32> = Vec::new();
    for event in events() {
        recent.push(event);
        if recent.len() > limit {
            recent.remove(0);
        }
    }
}

struct Lines {
    pending: Vec<String>,
}

impl Lines {
    fn flush(&mut self) {
        while !self.pending.is_empty() {
            let line = self.pending.remove(0); // want "removing at the front of `self.pending` in a loop"
            emit(line);
        }
    }
}
"#,
    );
}

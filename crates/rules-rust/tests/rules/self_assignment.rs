use crate::common::example;

#[test]
fn self_assignment() {
    example(
        "self-assignment",
        r#"
struct Counter {
    count: u32,
    cells: [u8; 4],
}

impl Counter {
    fn reset(&mut self, count: u32, i: usize) {
        self.count = self.count; // want "`self.count` is assigned to itself"
        self.cells[i] = self.cells[i]; // want "`self.cells[i]` is assigned to itself"
        let mut x = 1;
        x = x; // want "`x` is assigned to itself"
        x += x;
        self.count = count;
        next().count = next().count;
        let s = format!("{count}", count = count);
        let s = format!("{count}", count = count);
        let s = format!("{count}", count = count);
    }
}
"#,
    );
}

use crate::common::example;

#[test]
fn identical_operands() {
    example(
        "identical-operands",
        r#"
struct Point {
    x: i32,
    y: i32,
}

impl Point {
    fn same(&self, other: &Point) -> bool {
        self.x == self.x && self.y == other.y // want "both sides of `==` are `self.x`"
    }

    fn zero(&self) -> i32 {
        let d = self.x - self.x; // want "both sides of `-` are `self.x`"
        let ok = self.y > 0 || self.y > 0; // want "both sides of `||` are `self.y > 0`"
        let a = next() == next();
        let b = self.x + self.x;
        let c = self.x * self.x;
        let e = self.x == other_x;
        let f = u64::MAX % u64::MAX;
        let g = 1 == 1;
        d
    }
}
"#,
    );
}

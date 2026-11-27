mod common;

use common::example;

#[test]
fn identical_branches() {
    example(
        "identical-branches",
        r#"
function f(ok: boolean, n: number, items: number[]) {
  if (ok) { // want "both branches of this `if` do the same"
    n = g(n);
  } else {
    n = g(n);
  }
  if (n > 1) { // want "every branch of this `if` chain does the same"
    items.push(n);
  } else if (n > 0) {
    items.push(n);
  } else {
    items.push(n);
  }
  if (ok) n++; else n++; // want "both branches"
  if (n > 1) {
    items.push(n);
  } else if (n > 0) {
    items.push(n);
  }
  if (n > 1) {
    items.push(n);
  } else if (n > 0) {
    items.push(n);
  } else {
    items.push(1);
  }
  if (ok) {
  } else {
  }
  const a = ok ? items[n] : items[n]; // want "both outcomes of this conditional expression are `items[n]`"
  const b = ok ? this.n : this.n; // want "both outcomes"
  const c = ok ? n : n + 1;
  const d = n !== 1 ? "" : "";
  switch (n) {
    case 1:
      n = g(n);
      break;
    default:
      n = g(n);
      break;
  }
  return [a, b, c, d];
}

function narrowed(value: string | string[], kind: { type: "a" | "b" }, flag: string | true) {
  if (typeof value === "string") {
    use(value);
  } else {
    use(value);
  }
  if (Array.isArray(value)) {
    use(value);
  } else {
    use(value);
  }
  if (value instanceof Array) {
    use(value);
  } else {
    use(value);
  }
  if (kind.type === "a") {
    use(kind);
  } else {
    use(kind);
  }
  if (flag === true) {
    use(flag);
  } else {
    use(flag);
  }
  if ("length" in kind) {
    use(kind);
  } else {
    use(kind);
  }
  if (__DEV__) {
    use(kind);
  } else {
    use(kind);
  }
  return typeof value === "string" ? use(value) : use(value);
}

declare const __DEV__: boolean;
declare function use(value: unknown): void;
declare function g(n: number): number;
"#,
    );
}

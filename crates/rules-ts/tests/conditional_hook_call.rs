mod common;

use common::example_tsx;

#[test]
fn conditional_hook_call() {
    example_tsx(
        "conditional-hook-call",
        r#"
import { useEffect, useState } from "react";
export function Profile({ id }: { id?: string }) {
  if (id) {
    const [name] = useState(""); // want "`useState` is called inside an `if`"
    return <p>{name}</p>;
  }
  const value = id ? useMemoValue() : null; // want "`useMemoValue` is called in one branch of `?:`"
  useEffect(() => {}); // want "`useEffect` is called after an early `return`"
  return <p>{value}</p>;
}
export function useThing() {
  const [a] = useState(0);
  return a;
}
function helper(flag: boolean) {
  if (flag) {
    return useState(0);
  }
  return null;
}
function useMemoValue() {
  return 1;
}
export { helper };
"#,
    );
}

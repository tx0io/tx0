mod common;

use common::example;

#[test]
fn legacy_module_keyword() {
    example(
        "legacy-module-keyword",
        r#"
module Shapes { // want "`module` here declares a namespace"
  export const sides = 4;
}
namespace Colors {
  export const red = "red";
}
declare module "lib" {
  export const x: number;
}
"#,
    );
}

mod fixes;
use tx0_diagnostics::Applicability;

#[test]
fn legacy_module_keyword_fixes() {
    let (out, applicabilities) = fixes::fixed("legacy-module-keyword", "module A {}\n");
    assert!(applicabilities.iter().all(|a| *a == Applicability::Unsafe), "{applicabilities:?}");
    assert_eq!(out, "namespace A {}\n");
}

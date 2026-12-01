mod common;

use common::project_example;

#[test]
fn export_never_imported() {
    project_example(
        "export-never-imported",
        &[
            (
                "src/math.ts",
                r#"
export function add(a: number, b: number): number { // want "`add` is exported, but no module of the project imports it"
  return a + b;
}

export function subtract(a: number, b: number): number { // want "`subtract` is exported, but no module of the project imports it"
  return a - b;
}

export const PI = 3.14;
export type Pair = [number, number]; // want "`Pair` is exported, but no module of the project imports it"
export default add;
"#,
            ),
            (
                "src/strings.ts",
                "export function pad(s: string): string {\n  return s;\n}\nexport const unused = 1;\n",
            ),
            ("src/entry.ts", "export function main(): void {}\n"),
            ("src/index.ts", "export const fromIndex = 1;\n"),
            (
                "src/app.ts",
                r#"
import add, { PI } from "./math";
import * as strings from "./strings";
import "./index";

console.log(add(PI, 1), strings.pad("x"));
"#,
            ),
        ],
    );
}

#[test]
fn an_alias_with_an_extension_may_name_the_module() {
    project_example(
        "export-never-imported",
        &[
            ("env.mjs", "export const env = {};\nexport const other = 1;\n"),
            ("lib/config.ts", "import { other } from \"../env.mjs\";\n\nexport const c = other;\n"),
            (
                "app.tsx",
                "import { env } from \"@/env.mjs\";\nimport { c } from \"./lib/config\";\n\nconsole.log(env, c);\n",
            ),
        ],
    );
}

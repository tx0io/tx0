mod common;

use common::project_example;

#[test]
fn import_cycle() {
    project_example(
        "import-cycle",
        &[
            (
                "src/a.ts",
                "import { b } from \"./b\"; // want \"this import closes a cycle: ./a.ts -> ./b.ts -> ./c.ts -> ./a.ts\"\nexport const a = b;\n",
            ),
            (
                "src/b.ts",
                "import { c } from \"./c\"; // want \"this import closes a cycle: ./b.ts -> ./c.ts -> ./a.ts -> ./b.ts\"\nexport const b = c;\n",
            ),
            (
                "src/c.ts",
                "import type { Thing } from \"./d\";\nimport { a } from \"./a\"; // want \"this import closes a cycle: ./c.ts -> ./a.ts -> ./b.ts -> ./c.ts\"\nexport const c = 1;\nexport type T = Thing;\n",
            ),
            ("src/d.ts", "import { c } from \"./c\";\nexport interface Thing {}\nexport const d = c;\n"),
            ("src/e.ts", "export async function load() {\n  return import(\"./f\");\n}\n"),
            ("src/f.ts", "import { load } from \"./e\";\nexport const f = load;\n"),
        ],
    );
}

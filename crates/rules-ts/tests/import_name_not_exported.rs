mod common;

use common::project_example;

#[test]
fn import_name_not_exported() {
    project_example(
        "import-name-not-exported",
        &[
            (
                "src/util/format.ts",
                r#"
export function formatDate(d: Date): string {
  return d.toISOString();
}

export interface Options {
  utc: boolean;
}

const internal = 1;
export { internal as level };
export * from "./parse";
"#,
            ),
            (
                "src/util/parse.ts",
                "export const parseDate = (s: string) => new Date(s);\nexport default parseDate;\n",
            ),
            ("src/legacy.js", "module.exports.anything = 1;\n"),
            ("src/plain.js", "function helper() {}\n"),
            ("src/compiled.js", "export function shared() {}\n"),
            (
                "src/compiled.d.ts",
                "export declare function shared(): void;\nexport declare function typed(): void;\n",
            ),
            ("src/aliases.ts", "import * as ns from \"./util/format\";\nexport import Fmt = ns.Options;\n"),
            (
                "src/typed.js",
                "/**\n * @typedef {{ a: number }} Shape\n * @callback Maker\n */\nexport const make = () => 1;\n",
            ),
            ("src/ambient.d.ts", "type Hidden = number;\nexport declare const shown: number;\n"),
            (
                "src/app.ts",
                r#"
import { formatDate, Options, level, parseDate } from "./util/format";
import { formatTime } from "./util/format"; // want "`./util/format` does not export `formatTime`"
import { type Options as O, internal } from "./util/format.js"; // want "`./util/format.js` does not export `internal`"
import format from "./util/format"; // want "`./util/format` has no default export"
import parse from "./util/parse";
import * as all from "./util/format";
import { anything } from "./legacy";
import { helper } from "./plain";
import { typed } from "./compiled.js";
import { missing } from "./compiled";
import { readFile } from "node:fs";
import { gone } from "./nowhere";
import { Fmt } from "./aliases";
import type { Shape, Maker } from "./typed";
import { Hidden } from "./ambient";
export { formatDate as fd, removed } from "./util/format"; // want "`./util/format` does not export `removed`"

const loaded = import("./util/format");
"#,
            ),
        ],
    );
}

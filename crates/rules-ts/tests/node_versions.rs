//! Rules that suggest syntax or a function of a later Node, under the oldest Node that
//! `engines.node` of the package allows. The cases are those of express-session (Node
//! 0.8), multer (10.16) and sequelize (10).

mod common;

use tx0_rule::testing::{Setup, run_as};
use tx0_ts::Dialect;
use tx0_ts_rules::pack_with;

fn count(name: &str, path: &str, node: Option<&str>, text: &str) -> usize {
    let dialect = if std::path::Path::new(path).extension().is_some_and(|e| e == "ts") {
        Dialect::TYPESCRIPT
    } else {
        Dialect::JAVASCRIPT
    };
    let setup = Setup { path, project: node, ..Setup::default() };
    run_as(&pack_with(dialect, Vec::new()), common::rule(name).as_ref(), text, &setup).findings.len()
}

/// Checks that the rule finds something in `text` in a JavaScript file without a known Node
/// and from `from` on, and nothing under the Node `older`.
fn from(name: &str, from: &str, older: &str, text: &str) {
    let found = count(name, "lib/a.js", None, text);
    assert!(found > 0, "{name} finds something without a known Node");
    assert_eq!(count(name, "lib/a.js", Some(""), text), found, "{name} with an empty fact");
    assert_eq!(count(name, "lib/a.js", Some(from), text), found, "{name} under {from}");
    assert_eq!(count(name, "lib/a.js", Some("22.0"), text), found, "{name} under 22");
    assert_eq!(count(name, "lib/a.js", Some(older), text), 0, "{name} under {older}");
}

#[test]
fn syntax_of_later_nodes_in_javascript() {
    // express-session: engines.node ">= 0.8.0".
    from("no-var", "6.0", "0.8", "var store = {};\nmodule.exports = store;\n");
    from("object-shorthand", "6.0", "0.8", "function make(name) {\n  return { name: name };\n}\n");
    from(
        "arguments-object",
        "6.0",
        "0.8",
        "function all() {\n  for (const n of arguments) {\n    use(n);\n  }\n}\n",
    );
    from("apply-for-spread", "6.0", "0.8", "function call(fn, args) {\n  fn.apply(null, args);\n}\n");
    from(
        "concat-instead-of-template",
        "6.0",
        "0.8",
        "function greet(name, count) {\n  return \"Hello \" + name + \", you have \" + count + \" messages\";\n}\n",
    );
    from("this-alias", "6.0", "0.8", "function Store() {\n  const self = this;\n  self.n = 1;\n}\n");
    from(
        "prototype-method-assignment",
        "6.0",
        "0.8",
        "function Counter() {}\nCounter.prototype.inc = function () {\n  return 1;\n};\n",
    );
    // multer: engines.node ">= 10.16.0".
    from(
        "optional-chain-candidate",
        "14.0",
        "10.16",
        "function f(user) {\n  return user && user.profile;\n}\n",
    );
    from("nullish-ternary", "14.0", "10.16", "function f(n) {\n  return n != null ? n : \"x\";\n}\n");
}

#[test]
fn functions_of_later_nodes() {
    from(
        "has-own-property-call",
        "16.9",
        "10.16",
        "function has(obj, key) {\n  return Object.prototype.hasOwnProperty.call(obj, key);\n}\n",
    );
    from(
        "index-from-length",
        "16.6",
        "10.0",
        "function last(items) {\n  return items[items.length - 1];\n}\n",
    );
    from(
        "replace-with-global-regex",
        "15.0",
        "10.0",
        "function dashed(s) {\n  return s.replace(/ /g, \"-\");\n}\n",
    );
    from(
        "environment-specific-global",
        "12.0",
        "10.0",
        "function later(fn) {\n  window.setTimeout(fn, 10);\n}\n",
    );
    from(
        "index-of-existence",
        "6.0",
        "0.8",
        "function has(list, item) {\n  return list.indexOf(item) !== -1;\n}\n",
    );
    from(
        "prefix-test-by-hand",
        "6.0",
        "0.8",
        "function hidden(name) {\n  return name.indexOf(\".\") === 0;\n}\n",
    );
    // A library function is missing on an old Node in TypeScript as well.
    let text = "export function has(obj: object, key: string) {\n  return Object.prototype.hasOwnProperty.call(obj, key);\n}\n";
    assert_eq!(count("has-own-property-call", "a.ts", Some("10.16"), text), 0);
    assert_eq!(count("has-own-property-call", "a.ts", Some("16.9"), text), 1);
}

/// TypeScript compiles syntax down to its own target, so `engines.node` does not decide it.
#[test]
fn syntax_in_typescript_is_not_a_question_of_node() {
    let text =
        "export function f(user: { profile?: string } | undefined) {\n  return user && user.profile;\n}\n";
    assert_eq!(count("optional-chain-candidate", "a.ts", Some("10.16"), text), 1);
}

/// `require("node:fs")` works from Node 14.18 in the 14 line and from 16.0 on.
#[test]
fn node_protocol() {
    let text = "const fs = require(\"fs\");\nmodule.exports = fs;\n";
    let name = "node-builtin-without-protocol";
    for node in [None, Some("14.18"), Some("16.0"), Some("22.0")] {
        assert_eq!(count(name, "lib/a.js", node, text), 1, "{node:?}");
    }
    for node in ["10.16", "14.17", "15.3"] {
        assert_eq!(count(name, "lib/a.js", Some(node), text), 0, "{node}");
    }
}

/// React's packages name Node 0.10 in `engines.node`, but Babel compiles their sources
/// (`babel.config.js` and `flow-bin` at the root), so the syntax suggestions stay. Library
/// functions run as written and stay gated.
#[test]
fn compiled_javascript_keeps_its_syntax_suggestions() {
    let syntax = "function f(user) {\n  return user && user.profile;\n}\n";
    assert_eq!(count("optional-chain-candidate", "packages/r/src/a.js", Some("0.10 compiled"), syntax), 1);
    assert_eq!(count("optional-chain-candidate", "packages/r/src/a.js", Some("0.10"), syntax), 0);
    let api = "function has(obj, key) {\n  return Object.prototype.hasOwnProperty.call(obj, key);\n}\n";
    assert_eq!(count("has-own-property-call", "packages/r/src/a.js", Some("0.10 compiled"), api), 0);
}

use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::Context;

use crate::syntax::calls;

rule! {
    /// `sizeof($a)`, `join(',', $a)`, `is_integer($x)`: other names of `count`, `implode`
    /// and `is_int`. Readers have to know both names, and searches for one miss the other.
    /// The fix writes the main name.
    FunctionAlias,
    "function-alias",
    Strict,
    Note,
    ["style"],
    "a function is called by an alias of its main name",
}

const ALIASES: [(&str, &str); 16] = [
    ("sizeof", "count"),
    ("join", "implode"),
    ("chop", "rtrim"),
    ("is_integer", "is_int"),
    ("is_long", "is_int"),
    ("is_double", "is_float"),
    ("key_exists", "array_key_exists"),
    ("fputs", "fwrite"),
    ("ini_alter", "ini_set"),
    ("pos", "current"),
    ("strchr", "strstr"),
    ("doubleval", "floatval"),
    ("is_writeable", "is_writable"),
    ("show_source", "highlight_file"),
    ("diskfreespace", "disk_free_space"),
    ("socket_set_blocking", "stream_set_blocking"),
];

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for call in calls(cx) {
        let Some(&(alias, main)) = ALIASES.iter().find(|(a, _)| *a == call.name()) else { continue };
        let Some(callee) = call.node.first_child() else { continue };
        let r = callee.text_range();
        let leading = u32::from(callee.text().first() == Some(&b'\\'));
        found.push((call.node, Span::new(r.start + leading, r.end), alias, main));
    }
    for (node, span, alias, main) in found {
        cx.report(node, format!("`{alias}` is an alias of `{main}`"))
            .fix(
                Applicability::Safe,
                format!("call `{main}`"),
                vec![Edit { span, replacement: main.to_owned() }],
            )
            .emit();
    }
}

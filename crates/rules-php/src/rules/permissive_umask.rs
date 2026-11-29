use tx0_rule::Context;

use crate::syntax::{calls, int_value};

rule! {
    /// `umask(0)` or `umask(0002)`: a mask without the bit for others lets every file and
    /// directory the process creates from then on be writable by every user of the
    /// machine. Keep at least `022`.
    PermissiveUmask,
    "permissive-umask",
    Recommended,
    Warning,
    ["security", "cwe-732"],
    "the file creation mask lets other users write new files",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("umask(") {
        return;
    }
    let found: Vec<_> = calls(cx)
        .filter(|c| c.name() == "umask")
        .filter_map(|c| Some((c.node, c.arg(0).and_then(int_value)?)))
        .filter(|(_, mask)| mask & 0o002 == 0)
        .collect();
    for (node, mask) in found {
        cx.report(node, format!("the mask {mask:03o} lets other users write new files"))
            .note("keep at least 022")
            .emit();
    }
}

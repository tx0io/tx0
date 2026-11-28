use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::java::ClassRef;
use tx0_project::summary::flag;

use crate::typed::{chain_declares, declared, has_extends, plain_class, superclasses};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// `OutputStream.write(byte[], int, int)` and `FilterOutputStream`'s version of it call
/// `write(int)` once per byte, and `InputStream.read(byte[], int, int)` calls `read()` once per
/// byte. A subclass that overrides only the single-byte method makes every bulk transfer a loop
/// of virtual calls. For a `FilterInputStream`, whose bulk `read` passes to the wrapped stream
/// directly, it is worse: bulk reads skip the override altogether.
///
/// The class must reach `java.io.OutputStream`, `FilterOutputStream`, `InputStream` or
/// `FilterInputStream` through classes of the project, across files, none of which overrides
/// the array variant.
pub(crate) struct SingleByteStreamOverride(RuleInfo);

impl SingleByteStreamOverride {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "stream-without-bulk-override",
                Tier::Recommended,
                Level::Warning,
                &["performance"],
                "a stream class overrides the single-byte `read` or `write` but not the array variant",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for SingleByteStreamOverride {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SingleByteStreamOverride {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for SingleByteStreamOverride {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        let mut j = cx.java();
        for (decl, ty) in (0u32..).zip(&summary.types) {
            if !plain_class(summary, decl)
                || ty.flags & flag::ABSTRACT != 0
                || !has_extends(summary, decl)
                || (declared(summary, decl, "write", 1).is_none()
                    && declared(summary, decl, "read", 0).is_none())
            {
                continue;
            }
            let t = j.cx().own_type(decl);
            let Some(chain) = superclasses(&mut j, t) else { continue };
            let Some(jdk) =
                chain.iter().find_map(|s| s.class().filter(|c| !matches!(c, ClassRef::Project(_))).cloned())
            else {
                continue;
            };
            let base = j.qualified(&jdk);
            let (single, single_params, bulk) = match base.as_str() {
                "java.io.OutputStream" | "java.io.FilterOutputStream" => ("write", 1, "write"),
                "java.io.InputStream" | "java.io.FilterInputStream" => ("read", 0, "read"),
                _ => continue,
            };
            let Some(m) = declared(summary, decl, single, single_params) else { continue };
            if single_params == 1 && summary.str(summary.params_of(m)[0]) != "int" {
                continue;
            }
            if chain_declares(&mut j, t, bulk, &["byte[]", "int", "int"]) != Some(false) {
                continue;
            }
            let class_name = summary.nested_name(decl);
            let simple = base.rsplit('.').next().unwrap_or(&base).to_owned();
            j.cx()
                .report(m.anchor, format!("`{class_name}` overrides `{single}` of `{simple}` one byte at a time, but not `{bulk}(byte[], int, int)`"))
                .note("bulk transfers then go through the single-byte method for every byte")
                .emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, calls_named, qualified};
use crate::scope::Scopes;

/// `yaml.load(text)`: `PyYAML`'s full loaders build objects of any Python class a document
/// names, and so run code chosen by whoever wrote the document (CWE-502). `yaml.safe_load`
/// builds only plain values.
///
/// Reported are `yaml.unsafe_load` and `yaml.unsafe_load_all`, and `yaml.load` and
/// `yaml.load_all` without a loader or with `Loader`, `UnsafeLoader` or their C versions.
/// Versions of `PyYAML` before 5.1 used the unsafe loader when none was given, and later
/// versions refuse the call. A loader given in a variable is left alone.
pub(crate) struct YamlUnsafeLoad(RuleInfo);

impl YamlUnsafeLoad {
    pub(crate) fn new() -> Self {
        Self(info(
            "yaml-unsafe-load",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-502"],
            "YAML is read with a loader that can build any object",
        ))
    }
}

impl Default for YamlUnsafeLoad {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for YamlUnsafeLoad {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        let names = ["yaml.load", "yaml.load_all", "yaml.unsafe_load", "yaml.unsafe_load_all"];
        for (call, name) in calls_named(cx, &mut scopes, &names) {
            let Some(args) = Args::of(call) else { continue };
            let problem = if name.starts_with("yaml.unsafe") {
                Some(format!("`{name}` builds any object the document names"))
            } else {
                match args.get(1, "Loader") {
                    None if args.unpacked => None,
                    None => Some(format!("`{name}` without a safe loader can build any object")),
                    Some(loader) => {
                        let Some(scopes) = scopes.as_ref() else { continue };
                        unsafe_loader(scopes, loader)
                            .map(|l| format!("`{name}` with `{l}` builds any object the document names"))
                    }
                }
            };
            if let Some(message) = problem {
                cx.report(call, message).note("use `yaml.safe_load` or `Loader=yaml.SafeLoader`").emit();
            }
        }
    }
}

fn unsafe_loader(scopes: &Scopes<'_>, loader: tx0_syntax::SyntaxNode<'_>) -> Option<String> {
    let name = qualified(scopes, loader)?;
    let short = name.strip_prefix("yaml.")?;
    matches!(short, "Loader" | "UnsafeLoader" | "CLoader" | "CUnsafeLoader").then(|| short.to_owned())
}

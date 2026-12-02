//! Whether a project's target frameworks have the newer overloads of the base library, from
//! `TargetFramework` or `TargetFrameworks` in the project files of its directory or in a
//! `Directory.Build.props` above it.
//!
//! `Dictionary.TryAdd` and `string.Contains(char)`, `StartsWith(char)` and `EndsWith(char)`
//! came with .NET Core 2.1 and .NET Standard 2.1; the .NET Framework and .NET Standard 2.0
//! do not have them. Rules that suggest them ask through [`PROJECT`], which the checker
//! reads and keys into the cache. A project that targets several frameworks has to build
//! for each, so the oldest counts. Where nothing is known, these rules stay silent.

use tx0_rule::{Context, ProjectFile};

/// The project file of the rules that depend on the target framework.
pub(crate) const PROJECT: ProjectFile =
    ProjectFile { names: &["*.csproj", "Directory.Build.props"], fact: frameworks, inherit: true };

/// `modern` if every target framework has the newer overloads, `legacy` if one does not,
/// or an empty string if the project files name none.
fn frameworks(content: &str) -> String {
    let values = |name: &str| -> Vec<&str> {
        let open = format!("<{name}>");
        content
            .match_indices(&open)
            .filter_map(|(at, _)| {
                let start = at + open.len();
                let end = start + content[start..].find('<')?;
                Some(content[start..end].trim())
            })
            .collect()
    };
    let resolve = |value: &str| -> Option<String> {
        let mut value = value.to_owned();
        for _ in 0..4 {
            match value.strip_prefix("$(").and_then(|v| v.strip_suffix(')')) {
                Some(property) => (*values(property).first()?).clone_into(&mut value),
                None => return Some(value),
            }
        }
        None
    };
    let Some(list) = ["TargetFrameworks", "TargetFramework"]
        .iter()
        .find_map(|name| values(name).into_iter().find_map(resolve).filter(|v| !v.is_empty()))
    else {
        return String::new();
    };
    let mut targets = list.split(';').map(str::trim).filter(|t| !t.is_empty()).peekable();
    if targets.peek().is_none() {
        return String::new();
    }
    if targets.all(modern) { "modern" } else { "legacy" }.to_owned()
}

/// Whether a target framework moniker such as `net8.0`, `netcoreapp3.1` or `netstandard2.0`
/// has the newer overloads. `net48` and other monikers of the .NET Framework do not.
fn modern(moniker: &str) -> bool {
    let moniker = moniker.split('-').next().unwrap_or(moniker).to_ascii_lowercase();
    let at_least = |rest: &str, major: u32, minor: u32| {
        let mut parts = rest.split('.');
        let a: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        let b: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        (a, b) >= (major, minor)
    };
    if let Some(rest) = moniker.strip_prefix("netstandard") {
        at_least(rest, 2, 1)
    } else if let Some(rest) = moniker.strip_prefix("netcoreapp") {
        at_least(rest, 2, 1)
    } else if let Some(rest) = moniker.strip_prefix("net") {
        // `net5.0` and later have a dot; `net48` and `net472` are the .NET Framework.
        rest.contains('.') && at_least(rest, 5, 0)
    } else {
        false
    }
}

/// Whether every target framework of the checked file is known to have the newer
/// overloads. The rules that call it must declare [`PROJECT`] as their project file.
pub(crate) fn modern_library(cx: &Context<'_>) -> bool {
    cx.project() == Some("modern")
}

#[cfg(test)]
mod tests {
    use super::frameworks;

    #[test]
    fn target_frameworks() {
        let project = |inner: &str| {
            format!("<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup>{inner}</PropertyGroup></Project>")
        };
        assert_eq!(frameworks(&project("<TargetFramework>net8.0</TargetFramework>")), "modern");
        assert_eq!(frameworks(&project("<TargetFramework>netstandard2.0</TargetFramework>")), "legacy");
        assert_eq!(frameworks(&project("<TargetFramework>netstandard2.1</TargetFramework>")), "modern");
        assert_eq!(frameworks(&project("<TargetFramework>net48</TargetFramework>")), "legacy");
        assert_eq!(frameworks(&project("<TargetFramework>netcoreapp3.1</TargetFramework>")), "modern");
        assert_eq!(frameworks(&project("<TargetFramework>net8.0-windows</TargetFramework>")), "modern");
        assert_eq!(
            frameworks(&project("<TargetFrameworks>net8.0;netstandard2.0</TargetFrameworks>")),
            "legacy"
        );
        assert_eq!(frameworks(&project("<TargetFrameworks>net6.0; net8.0</TargetFrameworks>")), "modern");
        assert_eq!(frameworks(&project("<OutputType>Exe</OutputType>")), "");
        // A property of the project set in a Directory.Build.props above it, which follows.
        let module = project("<TargetFramework>$(LibraryFramework)</TargetFramework>");
        assert_eq!(frameworks(&module), "");
        let props = "<Project><PropertyGroup><LibraryFramework>netstandard2.0</LibraryFramework></PropertyGroup></Project>";
        assert_eq!(frameworks(&format!("{module}\n{props}")), "legacy");
    }
}

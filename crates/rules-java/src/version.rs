//! The Java version a file is written for, from the nearest build file: `pom.xml`,
//! `build.gradle` or `build.gradle.kts`.
//!
//! Rules that suggest a language feature or a library method of a later Java ask for the
//! version through [`BUILD_FILE`], which the checker reads and keys into the cache. Where
//! the build file names a version before the one the suggestion needs, the rule stays
//! silent. Where no version is known, the finding stays, but no fix writes code that an
//! older Java would not compile.

use tx0_rule::{Context, ProjectFile};

/// The project file of the rules that depend on the language version.
pub(crate) const BUILD_FILE: ProjectFile =
    ProjectFile {
    names: &["pom.xml", "build.gradle", "build.gradle.kts"],
    fact: java_version,
    inherit: false,
};

/// The Java release a build file compiles for, as a number such as `8` or `17`, or an
/// empty string if it names none.
fn java_version(content: &str) -> String {
    let found = if content.trim_start().starts_with('<') || content.contains("<project") {
        maven(content)
    } else {
        gradle(content)
    };
    found.map(|v| v.to_string()).unwrap_or_default()
}

/// The release of a Maven build: the compiler's `release`, else its `source`, from the
/// properties or the plugin configuration, with one `${property}` followed.
fn maven(content: &str) -> Option<u32> {
    let tag = |name: &str| -> Option<&str> {
        let open = format!("<{name}>");
        let start = content.find(&open)? + open.len();
        let end = start + content[start..].find('<')?;
        Some(content[start..end].trim())
    };
    let resolve = |value: &str| -> Option<u32> {
        match value.strip_prefix("${").and_then(|v| v.strip_suffix('}')) {
            Some(property) => number(tag(property)?),
            None => number(value),
        }
    };
    ["maven.compiler.release", "release", "maven.compiler.source", "source", "java.version"]
        .iter()
        .find_map(|name| tag(name).and_then(resolve))
}

/// The release of a Gradle build: `options.release`, a toolchain's language version, or
/// `sourceCompatibility`.
fn gradle(content: &str) -> Option<u32> {
    let after = |key: &str| -> Option<u32> {
        content.match_indices(key).find_map(|(at, _)| {
            let rest = &content[at + key.len()..];
            let rest = rest.trim_start_matches([' ', '=', '(', '\'', '"']);
            let rest = rest.strip_prefix("JavaVersion.").unwrap_or(rest);
            let rest =
                rest.strip_prefix("VERSION_").map_or_else(|| rest.to_owned(), |r| r.replacen('_', ".", 1));
            let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
            number(&rest[..end])
        })
    };
    ["options.release.set", "options.release", "JavaLanguageVersion.of", "sourceCompatibility"]
        .iter()
        .find_map(|key| after(key))
}

/// A Java version written as `8`, `1.8` or `17`.
fn number(text: &str) -> Option<u32> {
    let text = text.strip_prefix("1.").filter(|r| !r.is_empty()).unwrap_or(text);
    let major = text.split('.').next()?.parse().ok()?;
    (5..100).contains(&major).then_some(major)
}

/// Whether the checked file is known to be compiled for a Java before `release`.
pub(crate) fn before(cx: &Context<'_>, release: u32) -> bool {
    known(cx).is_some_and(|v| v < release)
}

/// Whether the checked file is known to be compiled for `release` or later.
pub(crate) fn at_least(cx: &Context<'_>, release: u32) -> bool {
    known(cx).is_some_and(|v| v >= release)
}

fn known(cx: &Context<'_>) -> Option<u32> {
    cx.project()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::java_version;

    #[test]
    fn versions_of_build_files() {
        let pom = "<project>\n<properties>\n<maven.compiler.release>8</maven.compiler.release>\n</properties>\n</project>";
        assert_eq!(java_version(pom), "8");
        let pom = "<project><properties><java.version>17</java.version></properties></project>";
        assert_eq!(java_version(pom), "17");
        let pom = "<project><properties><jdk>1.8</jdk></properties><build><plugins><plugin>\
                   <configuration><source>${jdk}</source></configuration></plugin></plugins></build></project>";
        assert_eq!(java_version(pom), "8");
        assert_eq!(java_version("<project><modelVersion>4.0.0</modelVersion></project>"), "");
        assert_eq!(java_version("java {\n    sourceCompatibility = JavaVersion.VERSION_1_8\n}\n"), "8");
        assert_eq!(java_version("java { sourceCompatibility = '11' }"), "11");
        assert_eq!(
            java_version("java {\n  toolchain {\n    languageVersion = JavaLanguageVersion.of(21)\n  }\n}\n"),
            "21"
        );
        assert_eq!(java_version("tasks.withType<JavaCompile> { options.release.set(17) }"), "17");
        assert_eq!(java_version("java.sourceCompatibility = JavaVersion.VERSION_17"), "17");
        assert_eq!(java_version("plugins { id 'java' }"), "");
    }
}

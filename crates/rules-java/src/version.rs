//! The Java version a file is written for, from the nearest build file: `pom.xml`,
//! `build.gradle` or `build.gradle.kts`, with the build logic of Gradle (`buildSrc`,
//! `build-logic`, `build-support`) beside it.
//!
//! Rules that suggest a language feature or a library method of a later Java ask for the
//! version through [`BUILD_FILE`], which the checker reads and keys into the cache. A build
//! file without a version is read together with the build files above it, so that a module
//! finds what its parent `pom.xml` or the root build script sets, and a property used in a
//! module and set in the parent resolves. Where the build file names a version before the
//! one the suggestion needs, the rule stays silent. Where no version is known, the finding
//! stays, but no fix writes code that Java 8 would not compile.

use tx0_rule::{Context, ProjectFile};

/// The project file of the rules that depend on the language version.
pub(crate) const BUILD_FILE: ProjectFile = ProjectFile {
    names: &["pom.xml", "build.gradle", "build.gradle.kts", "buildSrc/", "build-logic/", "build-support/"],
    fact: java_version,
    inherit: true,
};

/// The Java release a build file compiles for, as a number such as `8` or `17`, or an
/// empty string if it names none.
fn java_version(content: &str) -> String {
    let found = if content.trim_start().starts_with('<') || content.contains("<project") {
        maven(content).or_else(|| gradle(content))
    } else {
        gradle(content)
    };
    found.map(|v| v.to_string()).unwrap_or_default()
}

/// The release of a Maven build: the compiler's `release`, else its `source`, from the
/// properties or the plugin configuration, with `${property}` followed. The first value
/// that is a version counts, so that a module's settings come before its parent's, which
/// follow it. Profiles and comments are left out: a profile may set a later release for
/// newer compilers.
fn maven(content: &str) -> Option<u32> {
    let content = without(&without(content, "<!--", "-->"), "<profiles>", "</profiles>");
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
    let resolve = |value: &str| -> Option<u32> {
        let mut value = value.to_owned();
        for _ in 0..4 {
            match value.strip_prefix("${").and_then(|v| v.strip_suffix('}')) {
                Some(property) => (*values(property).first()?).clone_into(&mut value),
                None => return number(&value),
            }
        }
        None
    };
    [
        "maven.compiler.release",
        "release",
        "maven.compiler.source",
        "source",
        "maven.compiler.target",
        "java.version",
    ]
    .iter()
    .find_map(|name| values(name).into_iter().find_map(resolve))
}

/// `text` without the parts from `open` to `close`.
fn without(text: &str, open: &str, close: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(open) {
        out.push_str(&rest[..at]);
        rest = rest[at..].find(close).map_or("", |end| &rest[at + end + close.len()..]);
    }
    out.push_str(rest);
    out
}

/// The release of a Gradle build: `options.release`, else `sourceCompatibility`, else the
/// language version of a toolchain. Of several values of the same kind, as in branches for
/// different environments or modules, the oldest counts.
fn gradle(content: &str) -> Option<u32> {
    let content = without(&without(content, "/*", "*/"), "//", "\n");
    let after = |key: &str| -> Vec<u32> {
        content
            .match_indices(key)
            .filter_map(|(at, _)| {
                let rest = &content[at + key.len()..];
                let rest = rest.trim_start_matches([' ', '=', '(', '\'', '"']);
                let rest = rest.strip_prefix("JavaVersion.").unwrap_or(rest);
                let rest = rest
                    .strip_prefix("VERSION_")
                    .map_or_else(|| rest.to_owned(), |r| r.replacen('_', ".", 1));
                let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
                number(&rest[..end])
            })
            .collect()
    };
    [
        &["options.release.set", "options.release", "release.set"][..],
        &["sourceCompatibility"][..],
        &["JavaLanguageVersion.of", "jvmToolchain"][..],
    ]
    .iter()
    .find_map(|keys| keys.iter().flat_map(|key| after(key)).min())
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

    #[test]
    fn versions_of_build_files_read_with_their_parents() {
        // RxJava: a toolchain in a branch for an environment, and sourceCompatibility.
        let rxjava = "java {\n    toolchain {\n        if (\"true\".equals(buildWith11)) {\n            \
                      languageVersion = JavaLanguageVersion.of(11)\n        } else {\n            \
                      languageVersion = JavaLanguageVersion.of(8)\n        }\n    }\n    \
                      sourceCompatibility = JavaVersion.VERSION_1_8\n}\n";
        assert_eq!(java_version(rxjava), "8");
        assert_eq!(
            java_version("java { toolchain { languageVersion.set(JavaLanguageVersion.of(17)) } }"),
            "17"
        );
        assert_eq!(java_version("kotlin {\n    jvmToolchain(11)\n}\n"), "11");
        assert_eq!(java_version("// sourceCompatibility = 21\njava { sourceCompatibility = '11' }"), "11");
        // okio: a convention plugin of build-support, read with the root build script.
        let okio = "plugins { id(\"build-support\") }\n\nclass BuildSupport : Plugin<Project> {\n  \
                    extensions.configure<JavaPluginExtension> {\n    \
                    sourceCompatibility = JavaVersion.VERSION_1_8.toString()\n  }\n}\n";
        assert_eq!(java_version(okio), "8");
        // javalin: the property of a module is set in its parent, which follows it.
        let module = "<project><parent><artifactId>javalin-parent</artifactId></parent>\
                      <build><plugins><plugin><configuration><release>${jdk.version}</release>\
                      </configuration></plugin></plugins></build></project>";
        assert_eq!(java_version(module), "");
        let parent = "<project><properties><jdk.version>11</jdk.version></properties></project>";
        assert_eq!(java_version(&format!("{module}\n{parent}")), "11");
        // guice: the compiler in pluginManagement of the parent.
        let module = "<project><artifactId>guice</artifactId><build><plugins><plugin>\
                      <artifactId>maven-source-plugin</artifactId></plugin></plugins></build></project>";
        let parent = "<project><build><pluginManagement><plugins><plugin>\
                      <artifactId>maven-compiler-plugin</artifactId><configuration>\
                      <source>1.8</source><target>1.8</target></configuration></plugin>\
                      </plugins></pluginManagement></build></project>";
        assert_eq!(java_version(&format!("{module}\n{parent}")), "8");
        // A module's own setting comes before its parent's.
        let module =
            "<project><properties><maven.compiler.source>17</maven.compiler.source></properties></project>";
        let parent =
            "<project><properties><maven.compiler.source>1.8</maven.compiler.source></properties></project>";
        assert_eq!(java_version(&format!("{module}\n{parent}")), "17");
        // joda-time: a profile for newer compilers and a source directory are not the release.
        let joda = "<project><properties><maven.compiler.source>1.5</maven.compiler.source></properties>\
                    <build><plugins><plugin><configuration><sources><source>src/gen</source></sources>\
                    </configuration></plugin></plugins></build><profiles><profile><properties>\
                    <maven.compiler.release>9</maven.compiler.release></properties></profile></profiles>\
                    <!-- <maven.compiler.release>11</maven.compiler.release> --></project>";
        assert_eq!(java_version(joda), "5");
    }
}

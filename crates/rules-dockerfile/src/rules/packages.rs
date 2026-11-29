//! Package managers in RUN instructions. A build has no terminal, so a package manager that
//! asks for confirmation fails the build; the indexes and caches a step leaves behind stay
//! in its layer for good; versions that are not pinned change between builds. The concepts
//! follow the manuals of apt-get, apk, dnf, zypper and pip, and Docker's guide to writing
//! Dockerfiles.

use tx0_config::{Level, Tier};
use tx0_rule::Rule;
use tx0_syntax::SyntaxNode;

use super::rule;
use super::security::runs;
use crate::syntax::{Command, flags};

pub(super) fn all() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(AptWithoutYes::new()),
        Box::new(YumWithoutYes::new()),
        Box::new(AptUpdateAlone::new()),
        Box::new(AptListsKept::new()),
        Box::new(AptRecommends::new()),
        Box::new(AptUnpinned::new()),
        Box::new(AptUpgrade::new()),
        Box::new(ApkCacheKept::new()),
        Box::new(DnfCacheKept::new()),
        Box::new(PipCacheKept::new()),
        Box::new(PipUnpinned::new()),
        Box::new(NpmInstall::new()),
    ]
}

fn program(command: &Command) -> &str {
    command.program().map_or("", |p| p.rsplit('/').next().unwrap_or(p))
}

/// The subcommand of a package manager: the first word after the program that is not an
/// option.
fn subcommand(command: &Command) -> Option<&str> {
    command.args_from_program().iter().skip(1).find(|w| !w.starts_with('-')).map(String::as_str)
}

fn is_apt(command: &Command) -> bool {
    matches!(program(command), "apt-get" | "apt")
}

fn apt_installs(command: &Command) -> bool {
    is_apt(command) && subcommand(command) == Some("install")
}

/// Whether a step caches the package manager's files on a build cache mount, outside the
/// layer.
fn cache_mount(node: SyntaxNode<'_>) -> bool {
    flags(node).iter().any(|(name, value, _)| name == "mount" && value.contains("type=cache"))
}

/// Whether apt-get assumes yes: `-y`, `--yes`, `--assume-yes`, or `-qq`, which implies it.
fn apt_assumes_yes(command: &Command) -> bool {
    command.has_option(&["--yes", "--assume-yes", "--force-yes"], 'y')
        || command
            .words
            .iter()
            .any(|w| w.starts_with('-') && !w.starts_with("--") && w.matches('q').count() >= 2)
        || command.words.iter().any(|w| w.contains("Assume-Yes=true") || w.contains("Assume-Yes=1"))
}

rule!(
    AptWithoutYes,
    "apt-install-without-yes",
    Tier::Recommended,
    Level::Error,
    &["bug"],
    "apt-get installs packages without `-y`, so it waits for a confirmation that a build cannot give",
    |cx| {
        for (node, commands) in runs(cx) {
            let unanswered = commands.iter().any(|c| {
                is_apt(c)
                    && matches!(subcommand(c), Some("install" | "upgrade" | "dist-upgrade" | "full-upgrade"))
                    && !apt_assumes_yes(c)
            });
            if unanswered {
                cx.report(node, "apt-get asks for confirmation here and the build has no one to answer it")
                    .note("add `-y`")
                    .emit();
            }
        }
    }
);

rule!(
    YumWithoutYes,
    "yum-install-without-yes",
    Tier::Recommended,
    Level::Error,
    &["bug"],
    "yum, dnf or zypper installs packages without assuming yes, so it waits for a confirmation",
    |cx| {
        for (node, commands) in runs(cx) {
            let unanswered = commands.iter().find(|c| {
                let sub = subcommand(c);
                match program(c) {
                    "yum" | "dnf" => {
                        matches!(sub, Some("install" | "update" | "upgrade" | "groupinstall" | "reinstall"))
                            && !c.has_option(&["--assumeyes"], 'y')
                    }
                    "zypper" => {
                        matches!(sub, Some("install" | "in" | "update" | "up" | "dist-upgrade" | "dup"))
                            && !c.has_option(&["--non-interactive", "--no-confirm"], 'n')
                            && !c.has("-y")
                    }
                    _ => false,
                }
            });
            if let Some(command) = unanswered {
                let tool = program(command).to_owned();
                cx.report(
                    node,
                    format!("`{tool}` asks for confirmation here and the build has no one to answer it"),
                )
                .note(if tool == "zypper" { "add `-n` before the command" } else { "add `-y`" })
                .emit();
            }
        }
    }
);

rule!(
    AptUpdateAlone,
    "apt-update-in-own-step",
    Tier::Recommended,
    Level::Warning,
    &["bug"],
    "`apt-get update` runs in a step of its own, so later installs can use a stale cached index",
    |cx| {
        let steps = runs(cx);
        for (i, (node, commands)) in steps.iter().enumerate() {
            let updates = commands.iter().any(|c| is_apt(c) && subcommand(c) == Some("update"));
            let installs = commands.iter().any(apt_installs);
            if !updates || installs {
                continue;
            }
            let later = steps[i + 1..].iter().any(|(_, commands)| commands.iter().any(apt_installs));
            if later {
                cx.report(
                    *node,
                    "this index update is cached on its own, and a later install may use an old index",
                )
                .note("run `apt-get update` and `apt-get install` in the same RUN")
                .emit();
            }
        }
    }
);

fn removes(commands: &[Command], path: &str) -> bool {
    commands.iter().any(|c| program(c) == "rm" && c.words.iter().any(|w| w.starts_with(path)))
}

rule!(
    AptListsKept,
    "apt-lists-kept",
    Tier::Strict,
    Level::Note,
    &["performance"],
    "A step installs with apt-get and leaves the package lists in its layer",
    |cx| {
        for (node, commands) in runs(cx) {
            if cache_mount(node) || !commands.iter().any(apt_installs) {
                continue;
            }
            if !removes(&commands, "/var/lib/apt/lists") {
                cx.report(node, "the package lists stay in this layer and grow the image")
                    .note("end the RUN with `rm -rf /var/lib/apt/lists/*`")
                    .emit();
            }
        }
    }
);

rule!(
    AptRecommends,
    "apt-installs-recommends",
    Tier::Strict,
    Level::Note,
    &["performance"],
    "apt-get installs recommended packages as well as the ones named",
    |cx| {
        for (node, commands) in runs(cx) {
            let with = commands.iter().any(|c| {
                apt_installs(c)
                    && !c.has("--no-install-recommends")
                    && !c
                        .words
                        .iter()
                        .any(|w| w.contains("Install-Recommends=false") || w.contains("Install-Recommends=0"))
            });
            if with {
                cx.report(node, "recommended packages are installed too, which the image may not need")
                    .note("add `--no-install-recommends`")
                    .emit();
            }
        }
    }
);

/// The packages a command installs: words after the subcommand that are not options.
fn packages(command: &Command) -> impl Iterator<Item = &String> {
    let args = command.args_from_program();
    let after = args.iter().skip(1).position(|w| !w.starts_with('-')).map_or(args.len(), |i| i + 2);
    args[after..].iter().filter(|w| !w.starts_with('-') && !w.contains('$') && !w.contains('/')).filter(|w| {
        !std::path::Path::new(w.as_str()).extension().is_some_and(|e| e.eq_ignore_ascii_case("deb"))
    })
}

rule!(
    AptUnpinned,
    "apt-version-unpinned",
    Tier::Strict,
    Level::Note,
    &["maintainability"],
    "apt-get installs packages without a version, so the image changes with the archive",
    |cx| {
        for (node, commands) in runs(cx) {
            let unpinned =
                commands.iter().filter(|c| apt_installs(c)).flat_map(packages).find(|p| !p.contains('='));
            if let Some(package) = unpinned {
                cx.report(
                    node,
                    format!("`{package}` is installed in whatever version the archive has today"),
                )
                .note("pin versions as `package=version`")
                .emit();
            }
        }
    }
);

rule!(
    AptUpgrade,
    "apt-upgrade",
    Tier::Strict,
    Level::Note,
    &["maintainability"],
    "A step upgrades all packages of the base image, which a newer base image does better",
    |cx| {
        for (node, commands) in runs(cx) {
            if commands.iter().any(|c| {
                is_apt(c) && matches!(subcommand(c), Some("upgrade" | "dist-upgrade" | "full-upgrade"))
            }) {
                cx.report(node, "upgrading every package makes the build depend on the day it runs")
                    .note("build from a newer base image instead")
                    .emit();
            }
        }
    }
);

rule!(
    ApkCacheKept,
    "apk-cache-kept",
    Tier::Strict,
    Level::Note,
    &["performance"],
    "`apk add` keeps the package index in the layer",
    |cx| {
        for (node, commands) in runs(cx) {
            let kept = commands
                .iter()
                .any(|c| program(c) == "apk" && subcommand(c) == Some("add") && !c.has("--no-cache"));
            if kept && !cache_mount(node) && !removes(&commands, "/var/cache/apk") {
                cx.report(node, "the apk index stays in this layer").note("use `apk add --no-cache`").emit();
            }
        }
    }
);

rule!(
    DnfCacheKept,
    "dnf-cache-kept",
    Tier::Strict,
    Level::Note,
    &["performance"],
    "yum or dnf installs packages and leaves its cache in the layer",
    |cx| {
        for (node, commands) in runs(cx) {
            let installs = commands
                .iter()
                .any(|c| matches!(program(c), "yum" | "dnf") && subcommand(c) == Some("install"));
            let cleans = commands
                .iter()
                .any(|c| matches!(program(c), "yum" | "dnf") && subcommand(c) == Some("clean"))
                || removes(&commands, "/var/cache/yum")
                || removes(&commands, "/var/cache/dnf");
            if installs && !cleans && !cache_mount(node) {
                cx.report(node, "the package cache stays in this layer")
                    .note("end the RUN with `dnf clean all`")
                    .emit();
            }
        }
    }
);

fn pip_installs(command: &Command) -> bool {
    let p = program(command);
    (matches!(p, "pip" | "pip3") || (p.starts_with("python") && command.has("-m") && command.has("pip")))
        && command.has("install")
}

rule!(
    PipCacheKept,
    "pip-cache-kept",
    Tier::Strict,
    Level::Note,
    &["performance"],
    "pip installs packages and keeps its download cache in the layer",
    |cx| {
        let text = cx.text();
        if text.contains("PIP_NO_CACHE_DIR") {
            return;
        }
        for (node, commands) in runs(cx) {
            if !cache_mount(node) && commands.iter().any(|c| pip_installs(c) && !c.has("--no-cache-dir")) {
                cx.report(node, "pip's cache stays in this layer").note("add `--no-cache-dir`").emit();
            }
        }
    }
);

rule!(
    PipUnpinned,
    "pip-version-unpinned",
    Tier::Strict,
    Level::Note,
    &["maintainability"],
    "pip installs a package by name alone, so the image changes with each release of the package",
    |cx| {
        for (node, commands) in runs(cx) {
            let unpinned = commands.iter().filter(|c| pip_installs(c)).find_map(|c| {
                if c.has("-r") || c.has("--requirement") || c.has("-e") || c.has("-c") {
                    return None;
                }
                let args = c.args_from_program();
                let at = args.iter().position(|w| w == "install")? + 1;
                args[at..]
                    .iter()
                    .find(|w| {
                        !w.starts_with('-')
                            && !w.contains('$')
                            && !w.contains('/')
                            && !w.contains('.')
                            && !["==", ">=", "<=", "~=", "<", ">", "@", "!="].iter().any(|op| w.contains(op))
                    })
                    .cloned()
            });
            if let Some(package) = unpinned {
                cx.report(node, format!("`{package}` is installed in its newest version at build time"))
                    .note("pin it as `package==version`, or install from a requirements file")
                    .emit();
            }
        }
    }
);

rule!(
    NpmInstall,
    "npm-install-in-build",
    Tier::Strict,
    Level::Note,
    &["maintainability"],
    "`npm install` resolves dependencies anew in the build instead of installing the lock file",
    |cx| {
        for (node, commands) in runs(cx) {
            let resolves = commands.iter().any(|c| {
                program(c) == "npm"
                    && matches!(subcommand(c), Some("install" | "i"))
                    && c.args_from_program().iter().skip(2).all(|w| w.starts_with('-'))
            });
            if resolves {
                cx.report(
                    node,
                    "`npm install` may change the lock file and install other versions than it lists",
                )
                .note("use `npm ci`")
                .emit();
            }
        }
    }
);

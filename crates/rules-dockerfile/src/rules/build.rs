//! Instructions that do nothing, fail, or do something else than they seem to: a second
//! CMD replaces the first, COPY from a stage that does not exist fails, an argument
//! declared before FROM is empty inside a stage that does not declare it again
//! (Dockerfile reference: CMD, ENTRYPOINT, HEALTHCHECK, COPY --from, ARG and FROM), and
//! forms that work but have known drawbacks, such as ENTRYPOINT in shell form, which does
//! not pass signals to the program.

use std::collections::BTreeSet;

use tx0_config::{Level, Tier};
use tx0_dockerfile::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxKind, SyntaxNode};

use super::rule;
use super::security::{assignments, runs};
use crate::syntax::{Build, exec_form, flags, unquote, words};

pub(super) fn all() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(RepeatedCmd::new()),
        Box::new(RepeatedEntrypoint::new()),
        Box::new(RepeatedHealthcheck::new()),
        Box::new(CopyFromUnknownStage::new()),
        Box::new(DuplicateStageName::new()),
        Box::new(InvalidExposedPort::new()),
        Box::new(CopySourcesToFile::new()),
        Box::new(GlobalArgNotRedeclared::new()),
        Box::new(UnknownInstruction::new()),
        Box::new(RelativeWorkdir::new()),
        Box::new(ShellFormEntrypoint::new()),
        Box::new(ShellFormCmd::new()),
        Box::new(MaintainerInstruction::new()),
        Box::new(CdInRun::new()),
        Box::new(PathReplaced::new()),
        Box::new(MissingHealthcheck::new()),
        Box::new(PipeWithoutPipefail::new()),
    ]
}

/// The instructions of each stage, as nodes.
fn stages<'a>(cx: &Context<'a>) -> Vec<Vec<SyntaxNode<'a>>> {
    let build = cx.shared(Build::new);
    build.stages.iter().map(|s| s.instructions.iter().map(|&id| cx.tree().node(id)).collect()).collect()
}

/// Reports every instruction of `kind` in a stage but the last, which alone takes effect.
fn repeated(cx: &mut Context<'_>, kind: SyntaxKind, keyword: &str) {
    for stage in stages(cx) {
        let of_kind: Vec<SyntaxNode<'_>> = stage.into_iter().filter(|n| n.kind() == kind).collect();
        if let [earlier @ .., last] = of_kind.as_slice() {
            for node in earlier {
                cx.report(
                    *node,
                    format!("this {keyword} has no effect: a later {keyword} in the stage replaces it"),
                )
                .label(*last, "this one applies")
                .emit();
            }
        }
    }
}

rule!(
    RepeatedCmd,
    "repeated-cmd",
    Tier::Default,
    Level::Error,
    &["bug"],
    "A stage has several CMD instructions and only the last takes effect",
    |cx| repeated(cx, CMD_INSTR, "CMD")
);

rule!(
    RepeatedEntrypoint,
    "repeated-entrypoint",
    Tier::Default,
    Level::Error,
    &["bug"],
    "A stage has several ENTRYPOINT instructions and only the last takes effect",
    |cx| repeated(cx, ENTRYPOINT_INSTR, "ENTRYPOINT")
);

rule!(
    RepeatedHealthcheck,
    "repeated-healthcheck",
    Tier::Default,
    Level::Error,
    &["bug"],
    "A stage has several HEALTHCHECK instructions and only the last takes effect",
    |cx| repeated(cx, HEALTHCHECK_INSTR, "HEALTHCHECK")
);

rule!(
    CopyFromUnknownStage,
    "copy-from-unknown-stage",
    Tier::Default,
    Level::Error,
    &["bug"],
    "COPY --from names a stage that no earlier FROM defines",
    |cx| {
        let build = cx.shared(Build::new);
        if build.templated {
            return;
        }
        for (index, stage) in build.stages.iter().enumerate() {
            for &id in &stage.instructions {
                let node = cx.tree().node(id);
                if node.kind() != COPY_INSTR {
                    continue;
                }
                for (name, value, flag) in flags(node) {
                    // Images are named with a registry, a path or a tag; stages by plain words.
                    let image_like = value.contains(['/', ':', '.', '@', '$']);
                    if name == "from" && !value.is_empty() && !image_like && !build.is_stage(&value, index) {
                        let lower = value.to_ascii_lowercase();
                        let later =
                            build.stages[index..].iter().any(|s| s.alias.as_deref() == Some(lower.as_str()));
                        // A bare word is also a valid image name, such as `busybox` or `rust`:
                        // only a stage index, or a name a typo away from a stage, is a mistake.
                        let typo = build
                            .stages
                            .iter()
                            .filter_map(|s| s.alias.as_deref())
                            .any(|alias| near(alias, &lower));
                        if !later && !typo && !lower.bytes().all(|b| b.is_ascii_digit()) {
                            continue;
                        }
                        let why = if later { "is defined only later" } else { "is not defined" };
                        cx.report(
                            flag,
                            format!("stage `{value}` {why}, so Docker takes it for an image named `{value}`"),
                        )
                        .emit();
                    }
                }
            }
        }
    }
);

rule!(
    DuplicateStageName,
    "duplicate-stage-name",
    Tier::Default,
    Level::Error,
    &["bug"],
    "Two stages have the same name",
    |cx| {
        let mut seen: Vec<(String, SyntaxNode<'_>)> = Vec::new();
        for from in cx.nodes_of(FROM_INSTR) {
            let Some(alias) = from.child(ALIAS) else { continue };
            let Some(name) = alias.child_tokens().nth(1) else { continue };
            let name = String::from_utf8_lossy(name.text()).to_ascii_lowercase();
            if let Some((_, first)) = seen.iter().find(|(n, _)| *n == name) {
                cx.report(alias, format!("a stage named `{name}` exists already"))
                    .label(*first, "the first one")
                    .emit();
            } else {
                seen.push((name, alias));
            }
        }
    }
);

/// Whether two names differ by at most one edit or swap of neighbours (two for longer
/// names): a typo.
fn near(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let limit = if a.len().min(b.len()) >= 6 { 2 } else { 1 };
    if a.len().abs_diff(b.len()) > limit || a.len() > 64 || b.len() > 64 {
        return false;
    }
    // Edit distance with swaps of neighbouring letters, over the whole table.
    let width = b.len() + 1;
    let mut d = vec![0usize; (a.len() + 1) * width];
    for i in 0..=a.len() {
        for j in 0..=b.len() {
            d[i * width + j] = if i == 0 || j == 0 {
                i + j
            } else {
                let cost = usize::from(a[i - 1] != b[j - 1]);
                let mut best = (d[(i - 1) * width + j] + 1)
                    .min(d[i * width + j - 1] + 1)
                    .min(d[(i - 1) * width + j - 1] + cost);
                if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                    best = best.min(d[(i - 2) * width + j - 2] + 1);
                }
                best
            };
        }
    }
    d[a.len() * width + b.len()] <= limit
}

fn valid_port(word: &str) -> bool {
    let (ports, protocol) = word.split_once('/').unwrap_or((word, "tcp"));
    if !matches!(protocol.to_ascii_lowercase().as_str(), "tcp" | "udp" | "sctp") {
        return false;
    }
    let (low, high) = ports.split_once('-').unwrap_or((ports, ports));
    let port = |s: &str| s.parse::<u32>().ok().filter(|p| (1..=65535).contains(p));
    matches!((port(low), port(high)), (Some(l), Some(h)) if l <= h)
}

rule!(
    InvalidExposedPort,
    "invalid-exposed-port",
    Tier::Default,
    Level::Error,
    &["bug"],
    "EXPOSE names a port outside 1 to 65535 or a protocol other than tcp, udp and sctp",
    |cx| {
        if cx.shared(Build::new).templated {
            return;
        }
        for node in cx.nodes_of(EXPOSE_INSTR) {
            for word in words(node) {
                let word = unquote(&word);
                if !word.contains('$') && !valid_port(&word) {
                    cx.report(node, format!("`{word}` is not a port Docker accepts")).emit();
                }
            }
        }
    }
);

rule!(
    CopySourcesToFile,
    "copy-sources-to-file",
    Tier::Default,
    Level::Error,
    &["bug"],
    "COPY or ADD has several sources and a destination that does not end with `/`, which fails",
    |cx| {
        for node in cx.nodes_of(COPY_INSTR).chain(cx.nodes_of(ADD_INSTR)) {
            let args = exec_form(node).unwrap_or_else(|| words(node).iter().map(|w| unquote(w)).collect());
            if args.iter().any(|w| w.starts_with("<<")) || args.len() < 3 {
                continue;
            }
            let destination = &args[args.len() - 1];
            if !destination.ends_with('/')
                && !destination.contains('$')
                && destination != "."
                && destination != ".."
            {
                let keyword = if node.kind() == COPY_INSTR { "COPY" } else { "ADD" };
                cx.report(
                    node,
                    format!(
                        "{keyword} with {} sources needs a directory: end `{destination}` with `/`",
                        args.len() - 1
                    ),
                )
                .emit();
            }
        }
    }
);

/// The names a word refers to as `$NAME` or `${NAME...}`.
fn references(word: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = word.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' && i + 1 < bytes.len() {
            let (start, braced) = if bytes[i + 1] == b'{' { (i + 2, true) } else { (i + 1, false) };
            let len = bytes[start..].iter().take_while(|b| b.is_ascii_alphanumeric() || **b == b'_').count();
            if len > 0 && (braced || bytes[start].is_ascii_alphabetic() || bytes[start] == b'_') {
                out.push(&word[start..start + len]);
            }
            i = start + len;
        } else {
            i += 1;
        }
    }
    out
}

rule!(
    GlobalArgNotRedeclared,
    "global-arg-not-redeclared",
    Tier::Recommended,
    Level::Warning,
    &["bug"],
    "A stage uses an argument declared only before the first FROM, which is empty inside stages",
    |cx| {
        let build = cx.shared(Build::new);
        if build.templated || build.global_args.is_empty() {
            return;
        }
        let globals: BTreeSet<&str> = build.global_args.iter().map(|(n, _)| n.as_str()).collect();
        for stage in &build.stages {
            let mut declared: BTreeSet<String> = BTreeSet::new();
            let mut reported: BTreeSet<String> = BTreeSet::new();
            for &id in &stage.instructions {
                let node = cx.tree().node(id);
                if node.kind() == ARG_INSTR || node.kind() == ENV_INSTR {
                    for (name, _, _) in assignments(node) {
                        declared.insert(name);
                    }
                    if node.kind() == ARG_INSTR {
                        for word in words(node) {
                            declared.insert(word.split('=').next().unwrap_or(&word).to_owned());
                        }
                    }
                    continue;
                }
                if !matches!(
                    node.kind(),
                    RUN_INSTR
                        | COPY_INSTR
                        | ADD_INSTR
                        | WORKDIR_INSTR
                        | USER_INSTR
                        | LABEL_INSTR
                        | EXPOSE_INSTR
                        | VOLUME_INSTR
                ) {
                    continue;
                }
                let mut texts = words(node);
                texts.extend(flags(node).into_iter().map(|(_, v, _)| v));
                for text in &texts {
                    for name in references(text) {
                        if globals.contains(name)
                            && !declared.contains(name)
                            && reported.insert(name.to_owned())
                        {
                            cx.report(
                                node,
                                format!(
                                    "`{name}` is declared before FROM only, so it is empty in this stage"
                                ),
                            )
                            .note(format!("add `ARG {name}` inside the stage to take its value"))
                            .emit();
                        }
                    }
                }
            }
        }
    }
);

rule!(
    UnknownInstruction,
    "unknown-instruction",
    Tier::Default,
    Level::Error,
    &["bug"],
    "A line starts with a word that is no Dockerfile instruction",
    |cx| {
        if cx.shared(Build::new).templated {
            return;
        }
        for node in cx.nodes_of(UNKNOWN_INSTR) {
            let Some(keyword) = node.first_token() else { continue };
            let word = String::from_utf8_lossy(keyword.text()).into_owned();
            cx.report(node, format!("`{word}` is not an instruction, so the build fails here")).emit();
        }
    }
);

rule!(
    RelativeWorkdir,
    "relative-workdir",
    Tier::Recommended,
    Level::Warning,
    &["maintainability"],
    "WORKDIR is a relative path before any absolute one, so it depends on the base image's directory",
    |cx| {
        for stage in stages(cx) {
            if let Some(node) = stage.into_iter().find(|n| n.kind() == WORKDIR_INSTR) {
                let path = words(node).first().map(|w| unquote(w)).unwrap_or_default();
                let absolute = path == "."
                    || path.starts_with('/')
                    || path.starts_with('$')
                    || path.get(1..3) == Some(":\\")
                    || path.get(1..3) == Some(":/");
                if absolute {
                    continue;
                }
                cx.report(node, format!("`{path}` is relative to whatever directory the base image sets"))
                    .note("use an absolute path")
                    .emit();
            }
        }
    }
);

rule!(
    ShellFormEntrypoint,
    "shell-form-entrypoint",
    Tier::Recommended,
    Level::Warning,
    &["bug"],
    "ENTRYPOINT is in shell form, so the program runs under `sh -c` and does not get stop signals",
    |cx| {
        for node in cx.nodes_of(ENTRYPOINT_INSTR) {
            if node.child(SHELL_FORM).is_some() {
                cx.report(
                    node,
                    "in shell form the shell is process 1, and `docker stop` ends in a kill after a timeout",
                )
                .note("use the exec form, `ENTRYPOINT [\"program\", \"arg\"]`")
                .emit();
            }
        }
    }
);

rule!(
    ShellFormCmd,
    "shell-form-cmd",
    Tier::Strict,
    Level::Note,
    &["maintainability"],
    "CMD is in shell form, so the program runs under `sh -c` and does not get stop signals",
    |cx| {
        let has_entrypoint = cx.nodes_of(ENTRYPOINT_INSTR).next().is_some();
        if has_entrypoint {
            return;
        }
        for node in cx.nodes_of(CMD_INSTR) {
            if node.child(SHELL_FORM).is_some() {
                cx.report(
                    node,
                    "in shell form the shell is process 1 and stop signals do not reach the program",
                )
                .note("use the exec form, `CMD [\"program\", \"arg\"]`")
                .emit();
            }
        }
    }
);

rule!(
    MaintainerInstruction,
    "maintainer-instruction",
    Tier::Strict,
    Level::Note,
    &["style"],
    "MAINTAINER is deprecated in favor of a label",
    |cx| {
        for node in cx.nodes_of(MAINTAINER_INSTR) {
            cx.report(node, "MAINTAINER is deprecated")
                .note("use `LABEL org.opencontainers.image.authors=...`")
                .emit();
        }
    }
);

rule!(
    CdInRun,
    "cd-in-run",
    Tier::Strict,
    Level::Note,
    &["maintainability"],
    "A RUN instruction changes directory with `cd`, which lasts only for that step",
    |cx| {
        for (node, commands) in runs(cx) {
            let starts_with_cd = commands.first().is_some_and(|c| c.words.first().is_some_and(|w| w == "cd"))
                && commands.len() > 1;
            if starts_with_cd {
                cx.report(node, "`cd` lasts only for this step; later steps start in the WORKDIR")
                    .note("set the directory with WORKDIR")
                    .emit();
            }
        }
    }
);

rule!(
    PathReplaced,
    "path-replaced",
    Tier::Recommended,
    Level::Warning,
    &["bug"],
    "ENV sets PATH without the previous PATH, which drops the directories of the base image",
    |cx| {
        for node in cx.nodes_of(ENV_INSTR) {
            for (name, value, at) in assignments(node) {
                if name == "PATH"
                    && !value.contains("$PATH")
                    && !value.contains("${PATH}")
                    && !value.contains('$')
                {
                    cx.report(
                        at,
                        "PATH is replaced, so programs of the base image are no longer found by name",
                    )
                    .note("extend it: `PATH=/new/bin:$PATH`")
                    .emit();
                }
            }
        }
    }
);

rule!(
    MissingHealthcheck,
    "missing-healthcheck",
    Tier::Strict,
    Level::Note,
    &["maintainability"],
    "The image has no HEALTHCHECK, so a running but stuck container counts as healthy",
    |cx| {
        let build = cx.shared(Build::new);
        if build.templated || cx.nodes_of(HEALTHCHECK_INSTR).next().is_some() {
            return;
        }
        let Some(stage) = build.stages.last() else { return };
        let starts = stage
            .instructions
            .iter()
            .any(|&id| matches!(cx.tree().node(id).kind(), CMD_INSTR | ENTRYPOINT_INSTR));
        if starts {
            cx.report(
                cx.tree().node(stage.from),
                "the final stage starts a program but defines no HEALTHCHECK",
            )
            .emit();
        }
    }
);

rule!(
    PipeWithoutPipefail,
    "pipe-without-pipefail",
    Tier::Strict,
    Level::Note,
    &["bug"],
    "A RUN instruction pipes commands under `sh`, so the failure of a command before the last goes unnoticed",
    |cx| {
        let pipefail_shell = cx
            .nodes_of(SHELL_INSTR)
            .any(|n| exec_form(n).is_some_and(|args| args.iter().any(|a| a == "pipefail")));
        if pipefail_shell {
            return;
        }
        for (node, commands) in runs(cx) {
            if exec_form(node).is_some() {
                continue;
            }
            let piped = commands.iter().any(|c| c.piped_into_next);
            let set = commands.iter().any(|c| {
                c.words.first().is_some_and(|w| w == "set")
                    && c.words.iter().any(|w| {
                        w == "pipefail" || w.contains('o') && w.starts_with('-') && c.has("pipefail")
                    })
            });
            if piped && !set {
                cx.report(node, "the step succeeds when the last command of the pipe does, whatever the others did")
                    .note("start with `set -o pipefail &&`, or set `SHELL [\"/bin/bash\", \"-o\", \"pipefail\", \"-c\"]`")
                    .emit();
            }
        }
    }
);

#[cfg(test)]
mod tests {
    use super::{references, valid_port};

    #[test]
    fn ports() {
        for port in ["80", "8080/tcp", "53/udp", "7000-7010", "1/sctp"] {
            assert!(valid_port(port), "{port}");
        }
        for port in ["0", "70000", "80/http", "9-3", "abc"] {
            assert!(!valid_port(port), "{port}");
        }
    }

    #[test]
    fn variable_references() {
        assert_eq!(references("${A:-x}/$B_2/$$/c"), ["A", "B_2"]);
    }
}

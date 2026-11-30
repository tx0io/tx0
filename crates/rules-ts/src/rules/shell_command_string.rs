use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    BINARY_EXPR, CALL_EXPR, IMPORT_DECL, NAME, NAME_REF, OBJECT_EXPR, PROPERTY, STRING, TEMPLATE_EXPR,
    TRUE_KW,
};

use super::info;
use crate::fixed::{Sink, is_fixed};
use crate::scope::{Binding, BindingKind, Scopes, Target};
use crate::syntax::{
    arguments, callee, member, member_name_token, recovered, string_value, token_str, unparen,
};

/// `exec("git log " + branch)`, `execSync(`convert ${file} out.png`)`: `exec` and
/// `execSync` of `child_process` hand the whole string to a shell. A value spliced into it
/// that contains `;`, `|`, `$(...)` or quotes runs commands of its own. `execFile` and
/// `spawn` with an array of arguments run the program without a shell.
///
/// Reported are calls of `exec` or `execSync` imported from `child_process` or
/// `node:child_process`, by name or through the module object, whose command is built with
/// `+` or a template with substitutions, and calls of `spawn`, `spawnSync`, `execFile` or
/// `execFileSync` with `shell: true` and a built command.
pub(crate) struct ShellCommandString(RuleInfo);

impl ShellCommandString {
    pub(crate) fn new() -> Self {
        Self(info(
            "shell-command-string",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-78"],
            "a command line built from values is run through a shell by `child_process`",
        ))
    }
}

impl Default for ShellCommandString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ShellCommandString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["child_process"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("child_process") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(function) = child_process_function(&scopes, call) else { continue };
            let args = arguments(call);
            let Some(command) = args.first().map(|a| unparen(*a)) else { continue };
            if !built(command) || is_fixed(&scopes, command, Sink::Shell) {
                continue;
            }
            let shell = match function.as_str() {
                "exec" | "execSync" => true,
                "spawn" | "spawnSync" | "execFile" | "execFileSync" => args.iter().any(|a| shell_option(*a)),
                _ => false,
            };
            if !shell || recovered(call) {
                continue;
            }
            cx.report(
                call,
                format!("`{function}` runs this command line, built from values, through a shell"),
            )
            .note("run the program with `execFile` or `spawn` and an array of arguments")
            .emit();
        }
    }
}

/// Whether a command is built from pieces with `+` or a template with substitutions.
fn built(command: SyntaxNode<'_>) -> bool {
    (command.kind() == BINARY_EXPR && crate::syntax::operation(command).is_some_and(|o| o.operator == "+"))
        || (command.kind() == TEMPLATE_EXPR && command.children().next().is_some())
}

/// Whether an argument is an object literal with `shell: true`.
fn shell_option(arg: SyntaxNode<'_>) -> bool {
    let arg = unparen(arg);
    arg.kind() == OBJECT_EXPR
        && arg.children().filter(|p| p.kind() == PROPERTY).any(|p| {
            member_name_token(p).is_some_and(|t| token_str(t) == "shell")
                && p.children().last().is_some_and(|v| v.first_token().is_some_and(|t| t.kind() == TRUE_KW))
        })
}

/// The name of the `child_process` function a call calls, if it calls one.
fn child_process_function(scopes: &Scopes<'_>, call: SyntaxNode<'_>) -> Option<String> {
    let target = callee(call)?;
    if target.kind() == NAME_REF {
        let binding = import_binding(scopes, target)?;
        let specifier = binding.node;
        // `import { exec } from "child_process"` or `import { exec as run } ...`.
        let imported = specifier.first_token().map(token_str)?.to_owned();
        return (specifier.kind() == tx0_ts::kind::IMPORT_SPECIFIER).then_some(imported);
    }
    let (object, name) = member(target)?;
    let object = unparen(object);
    if object.kind() == NAME_REF {
        let binding = import_binding(scopes, object)?;
        return (binding.node.kind() != tx0_ts::kind::IMPORT_SPECIFIER).then(|| name.to_owned());
    }
    // `require("child_process").exec(...)`.
    let require = (object.kind() == CALL_EXPR).then(|| callee(object)).flatten()?;
    let module = arguments(object).first().copied()?;
    (require.kind() == NAME_REF && require.text() == b"require" && is_module(module)).then(|| name.to_owned())
}

/// The import of `child_process` that a name refers to, or the `require` of it that
/// initializes a constant of that name.
fn import_binding<'a>(scopes: &Scopes<'a>, name: SyntaxNode<'_>) -> Option<Binding<'a>> {
    let Target::Variable(var) = scopes.resolve(name) else { return None };
    let mut bindings = scopes.bindings(var);
    let (Some(binding), None) = (bindings.next(), bindings.next()) else { return None };
    match binding.kind {
        BindingKind::Import => {
            let decl = binding.node.ancestors().find(|a| a.kind() == IMPORT_DECL)?;
            let module = decl.child_tokens().find(|t| t.kind() == STRING)?;
            let value = string_value(module.text())?;
            (value == "child_process" || value == "node:child_process").then_some(binding)
        }
        BindingKind::Const => {
            let init = unparen(binding.node.children().last()?);
            let require = (init.kind() == CALL_EXPR).then(|| callee(init)).flatten()?;
            let module = arguments(init).first().copied()?;
            let plain = binding.node.first_child().is_some_and(|n| n.kind() == NAME);
            (plain && require.text() == b"require" && is_module(module)).then_some(binding)
        }
        _ => None,
    }
}

fn is_module(arg: SyntaxNode<'_>) -> bool {
    crate::syntax::string_constant(unparen(arg))
        .is_some_and(|m| m == "child_process" || m == "node:child_process")
}

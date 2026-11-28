use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::METHOD_DECL;
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::facts::{annotation_strings, annotation_value, annotations_named};
use super::info;
use crate::decl;
use crate::scope::type_child;

/// `@GetMapping("/users/{id}")` with a parameter `@PathVariable("userId") long id` fails on
/// every request: Spring looks for a variable `userId` in the path template, finds none
/// and answers with an error. The name of a path variable is the one given to
/// `@PathVariable`, or else the parameter's own name, and it must appear in braces in the
/// template of the method or its class, as the Spring MVC documentation describes.
///
/// Reported is a `@PathVariable` parameter whose name is in none of the templates of the
/// method's mapping annotation and of a `@RequestMapping` on its class. Templates must be
/// string literals; a parameter of type `Map` takes all variables and is left alone.
pub(crate) struct UnknownPathVariable(RuleInfo);

impl UnknownPathVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "unknown-path-variable",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a path variable parameter names a variable that the path template does not have",
        ))
    }
}

impl Default for UnknownPathVariable {
    fn default() -> Self {
        Self::new()
    }
}

const MAPPINGS: [&str; 6] =
    ["RequestMapping", "GetMapping", "PostMapping", "PutMapping", "DeleteMapping", "PatchMapping"];

impl Rule for UnknownPathVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            let mappings = annotations_named(method, &MAPPINGS);
            let [mapping] = mappings.as_slice() else { continue };
            let Some(mut variables) = template_variables(*mapping) else { continue };
            if let Some(class) = decl::owner_type(method) {
                for class_mapping in annotations_named(class, &["RequestMapping"]) {
                    let Some(more) = template_variables(class_mapping) else { continue };
                    variables.extend(more);
                }
            }
            for param in decl::parameters(method) {
                let Some(annotation) = annotations_named(param, &["PathVariable"]).into_iter().next() else {
                    continue;
                };
                if type_child(param).and_then(decl::simple_name).is_some_and(|n| n.ends_with(b"Map")) {
                    continue;
                }
                let named =
                    annotation_value(annotation, "value").or_else(|| annotation_value(annotation, "name"));
                let name = match named {
                    Some(value) => match annotation_strings(value).as_deref() {
                        Some([name]) => name.clone(),
                        _ => continue,
                    },
                    None => decl::name_text(param),
                };
                if name.is_empty() || variables.contains(&name) {
                    continue;
                }
                found.push((annotation, name));
            }
        }
        for (annotation, name) in found {
            cx.report(
                annotation,
                format!("the path template has no variable `{{{name}}}` for this parameter"),
            )
            .emit();
        }
    }
}

/// The names of the variables in the path templates of a mapping annotation; `None` when
/// a template is not a string literal. A mapping without a path has no variables.
fn template_variables(annotation: SyntaxNode<'_>) -> Option<Vec<String>> {
    let value = annotation_value(annotation, "value").or_else(|| annotation_value(annotation, "path"));
    let Some(value) = value else { return Some(Vec::new()) };
    let mut out = Vec::new();
    for template in annotation_strings(value)? {
        let mut depth = 0;
        let mut name = String::new();
        let mut in_name = false;
        for c in template.chars() {
            match c {
                '{' => {
                    depth += 1;
                    if depth == 1 {
                        in_name = true;
                        name.clear();
                    }
                }
                '}' => {
                    if depth == 1 && in_name {
                        out.push(std::mem::take(&mut name));
                    }
                    depth -= 1;
                    in_name = false;
                }
                ':' if depth == 1 => {
                    out.push(std::mem::take(&mut name));
                    in_name = false;
                }
                _ if depth == 1 && in_name && c != '*' => {
                    name.push(c);
                }
                _ => {}
            }
        }
    }
    out.retain(|n| !n.is_empty());
    Some(out)
}

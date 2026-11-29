use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    ANNOTATION, DECLARATOR, FIELD_ACCESS, LOCAL_VAR_DECL, METHOD_CALL, MODIFIERS, NAME, NAME_REF, PARAM,
    QUALIFIED_NAME,
};
use tx0_regex::Dialect;
use tx0_regex::redos::{Growth, Options, Semantics, Slow, analyze};
use tx0_rule::{Context, Rule};
use tx0_syntax::{NodeId, SyntaxNode};

use super::info;
use super::regex::sites;
use super::support::{enclosing_code, name_of};
use crate::scope::Scopes;
use crate::syntax::{Call, calls_named, one_line, unparen};

/// `Pattern.compile("^(\\w+\\s?)*$")`: on an input that almost matches, such as a long run of
/// letters followed by `!`, the matcher of `java.util.regex` tries exponentially many ways
/// to split the letters between the inner and the outer repetition before it gives up. A
/// request of a few dozen characters can keep a thread busy for minutes (CWE-1333).
///
/// The pattern is turned into an automaton and searched for ambiguity: a state that reaches
/// itself on one input along two paths makes the time exponential. Every candidate is then
/// confirmed by running the input it suggests on a backtracking matcher that follows the
/// pattern exactly, lookarounds, atomic groups and possessive quantifiers included, with
/// the semantics of the call (`matches` needs the whole input, `find`, `split` and
/// `replaceAll` search). The finding names that input. Patterns whose subject comes from a
/// request are reported by `regex-backtracking-on-input` instead.
pub(crate) struct RegexExponentialBacktracking(RuleInfo);

/// `Pattern.compile("\\s+$").matcher(text).find()`: each start position runs the repetition
/// to the end of the input before the anchor fails, so the time grows with the square of the
/// input length. Reported as for `regex-exponential-backtracking`, when the confirmed growth
/// is a polynomial of degree two or more.
pub(crate) struct RegexPolynomialBacktracking(RuleInfo);

/// A pattern that takes exponential or polynomial time, as the two rules above find, applied
/// to request input: a parameter annotated as request data (`@RequestParam`,
/// `@PathVariable`, `@QueryParam` and the like) or the result of `getParameter`,
/// `getHeader`, `getQueryString` and the other readers of a servlet request, directly or
/// through a local variable of the same method. The same readers called on a receiver named
/// as a response read what a server sent back and are not counted.
pub(crate) struct RegexBacktrackingOnInput(RuleInfo);

impl RegexExponentialBacktracking {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-exponential-backtracking",
            Tier::Default,
            Level::Warning,
            &["bug", "security", "cwe-1333"],
            "a regular expression takes exponential time on some inputs, confirmed with an input that shows it",
        ))
    }
}

impl RegexPolynomialBacktracking {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-polynomial-backtracking",
            Tier::All,
            Level::Note,
            &["performance", "security", "cwe-1333"],
            "a regular expression takes quadratic or higher polynomial time on some inputs, confirmed with an input that shows it",
        ))
    }
}

impl RegexBacktrackingOnInput {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-backtracking-on-input",
            Tier::All,
            Level::Error,
            &["bug", "security", "cwe-1333"],
            "a regular expression that takes super-linear time is matched against request input",
        ))
    }
}

/// A slow pattern of the file: where to report it, and the request input it is matched
/// against, if any.
struct Found {
    node: NodeId,
    slow: Slow,
    input: Option<NodeId>,
}

fn found(cx: &Context<'_>) -> std::rc::Rc<Vec<Found>> {
    let scopes = Scopes::of(cx);
    cx.shared(|_| collect(cx, &scopes))
}

fn collect(cx: &Context<'_>, scopes: &Scopes<'_>) -> Vec<Found> {
    let mut out = Vec::new();
    for site in sites(cx, scopes) {
        let Ok(root) = &site.parsed else { continue };
        if !site.flags_known() {
            continue;
        }
        let Some(call) = site.node.parent().and_then(SyntaxNode::parent).filter(|c| c.kind() == METHOD_CALL)
        else {
            continue;
        };
        let Some(parts) = Call::of(call) else { continue };
        let options = Options {
            ignore_case: site.has_flag("CASE_INSENSITIVE", 'i'),
            dot_all: site.has_flag("DOTALL", 's'),
            multiline: site.has_flag("MULTILINE", 'm'),
        };
        let (semantics, subjects) = usage(cx, call, &parts, &site.method);
        let Some(slow) = analyze(root, Dialect::Java, options, semantics) else { continue };
        let input = subjects.into_iter().find_map(|s| request_input(s, 3)).map(SyntaxNode::id);
        out.push(Found { node: site.node.id(), slow, input });
    }
    out
}

/// How a pattern is matched and against what: the semantics of the call, and the subjects.
fn usage<'a>(
    cx: &Context<'a>,
    call: SyntaxNode<'a>,
    parts: &Call<'a>,
    method: &str,
) -> (Semantics, Vec<SyntaxNode<'a>>) {
    match method {
        "matches" => {
            let args: Vec<_> = parts.arguments().collect();
            let subject = if args.len() == 2 { args.get(1).copied() } else { parts.receiver };
            (Semantics::Full, subject.into_iter().collect())
        }
        "split" | "replaceAll" | "replaceFirst" => (Semantics::Search, parts.receiver.into_iter().collect()),
        _ => compiled_usage(cx, call),
    }
}

/// How the `Pattern` that `Pattern.compile` returns is used: in a chain, or through the
/// variable or field it is stored in. Uses that disagree, or none found, count as matching a
/// prefix, the semantics that takes the least time.
fn compiled_usage<'a>(cx: &Context<'a>, compile: SyntaxNode<'a>) -> (Semantics, Vec<SyntaxNode<'a>>) {
    let mut uses: Vec<SyntaxNode<'a>> = Vec::new();
    if let Some(declarator) = compile.parent().filter(|p| p.kind() == DECLARATOR)
        && let Some(name) = name_of(declarator)
    {
        for (node, call) in
            calls_named(cx, &["matcher", "split", "splitAsStream", "asPredicate", "asMatchPredicate"])
        {
            let Some(receiver) = call.receiver.map(unparen) else { continue };
            let named = match receiver.kind() {
                k if k == NAME_REF => receiver.text() == name.as_bytes(),
                k if k == FIELD_ACCESS => receiver.last_token().is_some_and(|t| t.text() == name.as_bytes()),
                _ => false,
            };
            if named {
                uses.push(node);
            }
        }
    } else if compile.parent().is_some_and(|p| p.kind() == METHOD_CALL) {
        uses.push(compile.parent().unwrap_or(compile));
    }
    let mut semantics: Option<Semantics> = None;
    let mut subjects = Vec::new();
    for use_ in uses {
        let Some(call) = Call::of(use_) else { continue };
        let s = match String::from_utf8_lossy(call.name.text()).as_ref() {
            "split" | "splitAsStream" | "asPredicate" => Semantics::Search,
            "asMatchPredicate" => Semantics::Full,
            "matcher" => {
                subjects.extend(call.arguments().next());
                match use_.parent().filter(|p| p.kind() == METHOD_CALL).and_then(Call::of) {
                    Some(next) if next.named("matches") => Semantics::Full,
                    Some(next)
                        if next.named("find") || next.named("replaceAll") || next.named("replaceFirst") =>
                    {
                        Semantics::Search
                    }
                    _ => Semantics::Prefix,
                }
            }
            _ => Semantics::Prefix,
        };
        if matches!(
            String::from_utf8_lossy(call.name.text()).as_ref(),
            "split" | "splitAsStream" | "asPredicate" | "asMatchPredicate"
        ) {
            subjects.extend(call.arguments().next());
        }
        semantics = Some(match semantics {
            None => s,
            Some(old) if old == s => s,
            Some(_) => Semantics::Prefix,
        });
    }
    (semantics.unwrap_or(Semantics::Prefix), subjects)
}

/// Methods of a servlet request that return what the client sent.
const INPUT_METHODS: [&str; 14] = [
    "getParameter",
    "getParameterValues",
    "getParameterMap",
    "getHeader",
    "getHeaders",
    "getQueryString",
    "getRequestURI",
    "getRequestURL",
    "getPathInfo",
    "getServletPath",
    "getCookies",
    "getReader",
    "getInputStream",
    "getPart",
];

/// Annotations of parameters that carry request data.
const INPUT_ANNOTATIONS: [&str; 13] = [
    "RequestParam",
    "PathVariable",
    "RequestHeader",
    "CookieValue",
    "RequestBody",
    "RequestPart",
    "MatrixVariable",
    "QueryParam",
    "PathParam",
    "FormParam",
    "HeaderParam",
    "CookieParam",
    "MatrixParam",
];

/// Where request input enters an expression, if it does: a call of a request reader in it,
/// or a name of an annotated parameter or of a local variable initialised with input.
fn request_input(expr: SyntaxNode<'_>, depth: u32) -> Option<SyntaxNode<'_>> {
    for node in std::iter::once(expr).chain(expr.descendants()) {
        if let Some(call) = Call::of(node)
            && INPUT_METHODS.iter().any(|m| call.named(m))
            && !call.receiver.is_some_and(response)
        {
            return Some(node);
        }
        if node.kind() == NAME_REF && depth > 0 {
            let name = node.text();
            let code = enclosing_code(node)?;
            for decl in code.descendants() {
                if decl.text_range().start > node.text_range().start {
                    break;
                }
                if decl.kind() == PARAM
                    && name_of(decl).is_some_and(|n| n.as_bytes() == name)
                    && decl.child(MODIFIERS).is_some_and(|m| {
                        m.children()
                            .filter(|a| a.kind() == ANNOTATION)
                            .any(|a| annotation_name(a).is_some_and(|t| INPUT_ANNOTATIONS.contains(&t)))
                    })
                {
                    return decl.child(NAME).or(Some(decl));
                }
                if decl.kind() == DECLARATOR
                    && decl.parent().is_some_and(|p| p.kind() == LOCAL_VAR_DECL)
                    && name_of(decl).is_some_and(|n| n.as_bytes() == name)
                    && let Some(init) = decl.children().last()
                    && init.kind() != NAME
                    && let Some(found) = request_input(init, depth - 1)
                {
                    return Some(found);
                }
            }
        }
    }
    None
}

/// Whether a receiver is named as a response, as `responseEntity` in
/// `responseEntity.getHeaders()`: the headers of a response come from the server the code
/// called, not from the client.
fn response(receiver: SyntaxNode<'_>) -> bool {
    let text = String::from_utf8_lossy(receiver.text()).to_ascii_lowercase();
    text.contains("response") || text.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w == "resp")
}

/// The last identifier of an annotation's name, as `RequestParam` in
/// `@org.springframework.web.bind.annotation.RequestParam("q")`.
fn annotation_name(annotation: SyntaxNode<'_>) -> Option<&str> {
    let name = annotation.child(QUALIFIED_NAME)?;
    std::str::from_utf8(name.last_token()?.text()).ok()
}

fn report(cx: &mut Context<'_>, f: &Found) {
    let tree = cx.tree();
    let node = tree.node(f.node);
    let mut message = f.slow.message();
    if let Some(input) = f.input {
        let input = tree.node(input);
        message =
            format!("{message}, and it is matched against request input from `{}`", one_line(cx, input));
        cx.report(node, message).label(input, "the input").note(f.slow.note()).emit();
    } else {
        cx.report(node, message).note(f.slow.note()).emit();
    }
}

impl Rule for RegexExponentialBacktracking {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for f in found(cx).iter().filter(|f| f.input.is_none() && f.slow.growth == Growth::Exponential) {
            report(cx, f);
        }
    }
}

impl Rule for RegexPolynomialBacktracking {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for f in found(cx).iter().filter(|f| f.input.is_none() && f.slow.growth != Growth::Exponential) {
            report(cx, f);
        }
    }
}

impl Rule for RegexBacktrackingOnInput {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for f in found(cx).iter().filter(|f| f.input.is_some()) {
            report(cx, f);
        }
    }
}

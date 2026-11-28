//! Components, hooks and state of React as the React rules find them in a file.

use tx0_rule::Context;
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARRAY_PATTERN, ARROW_FUNCTION, BINDING_ELEMENT, BLOCK, CALL_EXPR, CLASS_BODY, CLASS_DECL, CLASS_EXPR,
    DECLARATOR, EXTENDS_CLAUSE, FUNCTION_DECL, FUNCTION_EXPR, NAME, NAME_REF, RETURN_STMT,
};

use crate::syntax::{FUNCTIONS, callee, member, unparen};

/// The hooks that React itself provides.
pub(super) const BUILT_IN_HOOKS: &[&str] = &[
    "useState",
    "useEffect",
    "useContext",
    "useReducer",
    "useCallback",
    "useMemo",
    "useRef",
    "useLayoutEffect",
    "useImperativeHandle",
    "useTransition",
    "useDeferredValue",
    "useId",
    "useSyncExternalStore",
    "useInsertionEffect",
    "useActionState",
    "useOptimistic",
    "useDebugValue",
];

/// Whether a name is that of a hook: `use` followed by a capital letter.
pub(super) fn hook_name(name: &str) -> bool {
    name.strip_prefix("use").is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase()))
}

/// The name of the hook a call calls, `useState` for both `useState(...)` and
/// `React.useState(...)`.
pub(super) fn hook(call: SyntaxNode<'_>) -> Option<String> {
    let target = callee(call)?;
    if !target.last_token().is_some_and(|t| t.text().starts_with(b"use")) {
        return None;
    }
    let name = if target.kind() == NAME_REF {
        String::from_utf8_lossy(target.text()).into_owned()
    } else {
        let (object, name) = member(target)?;
        (object.kind() == NAME_REF && object.text() == b"React").then(|| name.to_owned())?
    };
    hook_name(&name).then_some(name)
}

/// The name of a function: its own, or that of the variable it initializes.
pub(super) fn function_name(function: SyntaxNode<'_>) -> Option<String> {
    if let Some(name) = function.child(NAME).filter(|_| function.kind() != ARROW_FUNCTION) {
        return Some(String::from_utf8_lossy(name.text()).into_owned());
    }
    let mut node = function;
    // `const Button = memo(() => ...)` and `forwardRef(...)` name the function inside.
    while let Some(parent) = node.parent() {
        if parent.kind() == tx0_ts::kind::ARG_LIST || parent.kind() == CALL_EXPR {
            node = parent;
            continue;
        }
        break;
    }
    let declarator = node.parent().filter(|p| p.kind() == DECLARATOR)?;
    let name = declarator.first_child().filter(|n| n.kind() == NAME)?;
    Some(String::from_utf8_lossy(name.text()).into_owned())
}

/// Whether a node is a function declaration, function expression or arrow function.
pub(super) fn is_plain_function(node: SyntaxNode<'_>) -> bool {
    [FUNCTION_DECL, FUNCTION_EXPR, ARROW_FUNCTION].contains(&node.kind())
}

/// Whether a function is a component by its name, which starts with a capital letter.
pub(super) fn is_component(function: SyntaxNode<'_>) -> bool {
    is_plain_function(function)
        && function_name(function).is_some_and(|n| n.starts_with(|c: char| c.is_ascii_uppercase()))
}

/// Whether a function is a component or a custom hook by its name.
pub(super) fn is_component_or_hook(function: SyntaxNode<'_>) -> bool {
    is_plain_function(function)
        && function_name(function)
            .is_some_and(|n| n.starts_with(|c: char| c.is_ascii_uppercase()) || hook_name(&n))
}

/// The innermost function around a node.
pub(super) fn enclosing_function(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    node.ancestors().find(|a| FUNCTIONS.contains(&a.kind()))
}

/// Whether the file may use React: it mentions `react` or contains JSX.
pub(super) fn uses_react(cx: &Context<'_>) -> bool {
    let text = cx.text();
    text.contains("react") || text.contains("React") || text.contains("/>") || text.contains("</")
}

/// A state variable and its setter from `const [value, setValue] = useState(...)`.
#[derive(Clone, Copy, Debug)]
pub(super) struct State<'a> {
    pub(super) value: Option<SyntaxNode<'a>>,
    pub(super) setter: SyntaxNode<'a>,
    pub(super) call: SyntaxNode<'a>,
    /// The component or hook that owns the state.
    pub(super) owner: SyntaxNode<'a>,
}

/// The state variables declared with `useState` or `useReducer` in the file.
pub(super) fn states<'a>(cx: &Context<'a>) -> Vec<State<'a>> {
    if !cx.text().contains("useState") && !cx.text().contains("useReducer") {
        return Vec::new();
    }
    let mut out = Vec::new();
    for call in cx.nodes_of(CALL_EXPR) {
        if !matches!(hook(call).as_deref(), Some("useState" | "useReducer")) {
            continue;
        }
        let Some(declarator) = call.parent().filter(|p| p.kind() == DECLARATOR) else { continue };
        let Some(pattern) = declarator.first_child().filter(|p| p.kind() == ARRAY_PATTERN) else { continue };
        let names: Vec<Option<SyntaxNode<'a>>> = pattern
            .children()
            .map(|e| {
                if e.kind() == BINDING_ELEMENT { e.first_child().filter(|n| n.kind() == NAME) } else { None }
            })
            .collect();
        let (Some(value), Some(Some(setter))) = (names.first().copied(), names.get(1).copied()) else {
            continue;
        };
        let Some(owner) = enclosing_function(call) else { continue };
        out.push(State { value, setter, call, owner });
    }
    out
}

/// Whether a class extends `Component` or `PureComponent`, of React or imported by name.
pub(super) fn is_class_component(class: SyntaxNode<'_>) -> bool {
    class_base(class).is_some()
}

/// The base of a class component: `Component` or `PureComponent`.
pub(super) fn class_base(class: SyntaxNode<'_>) -> Option<&'static str> {
    if class.kind() != CLASS_DECL && class.kind() != CLASS_EXPR {
        return None;
    }
    let extends = class.child(EXTENDS_CLAUSE)?;
    let base = extends.first_child()?.first_child().map(unparen)?;
    let text = base.text();
    match text {
        b"Component" | b"React.Component" => Some("Component"),
        b"PureComponent" | b"React.PureComponent" => Some("PureComponent"),
        _ => None,
    }
}

/// The class components of the file with their bodies.
pub(super) fn class_components<'a>(cx: &Context<'a>) -> Vec<(SyntaxNode<'a>, SyntaxNode<'a>)> {
    if !cx.text().contains("Component") {
        return Vec::new();
    }
    let mut out: Vec<_> = cx
        .nodes_of(CLASS_DECL)
        .chain(cx.nodes_of(CLASS_EXPR))
        .filter(|c| is_class_component(*c))
        .filter_map(|c| Some((c, c.child(CLASS_BODY)?)))
        .collect();
    out.sort_by_key(|(c, _)| c.id().0);
    out
}

/// Whether a function returns JSX in one of its own `return` statements or as the
/// expression of an arrow function.
pub(super) fn returns_jsx(function: SyntaxNode<'_>) -> bool {
    if function.kind() == ARROW_FUNCTION
        && let Some(body) = function.children().last().filter(|b| b.kind() != BLOCK)
    {
        return jsx_value(body);
    }
    let Some(block) = function.child(BLOCK) else { return false };
    crate::syntax::own_descendants(block)
        .into_iter()
        .filter(|n| n.kind() == RETURN_STMT)
        .any(|r| r.first_child().is_some_and(jsx_value))
}

/// Whether an expression is JSX, possibly in parentheses or one branch of `?:` or `&&`.
fn jsx_value(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if crate::jsx::is_element(expr) {
        return true;
    }
    if expr.kind() == tx0_ts::kind::CONDITIONAL_EXPR || expr.kind() == tx0_ts::kind::BINARY_EXPR {
        return expr.children().skip(1).any(jsx_value);
    }
    false
}

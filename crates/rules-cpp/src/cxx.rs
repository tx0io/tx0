//! Questions about C++ syntax that the rules of C++ itself ask: names with their
//! namespaces, member calls, the arguments of calls, and the classes a file defines.

use tx0_cpp::kind::{
    ARG_LIST, CLASS_SPEC, COMMA, COMPOUND_STMT, DESTRUCTOR_NAME, FIELD_EXPR, FUNCTION_DECLARATOR,
    FUNCTION_DEF, INIT_DECLARATOR, INITIALIZER_LIST, L_BRACE, L_PAREN, LAMBDA_EXPR, NAME, NAME_REF,
    OPERATOR_NAME, PARAM, PARAM_LIST, QUALIFIED_NAME, R_BRACE, R_PAREN, TEMPLATE_ARGS, TEMPLATE_ID,
    TYPEDEF_NAME, USING_DIRECTIVE,
};
use tx0_rule::Context;
use tx0_syntax::{Element, SyntaxNode};

/// The identifiers of a name, segment by segment: `std::vector<int>::size_type` gives
/// `std`, `vector`, `size_type`. Template arguments are left out. `None` for names with a
/// segment that is not a plain identifier, as `decltype(x)::type`.
pub(crate) fn segments(name: SyntaxNode<'_>) -> Option<Vec<&[u8]>> {
    match name.kind() {
        k if k == NAME_REF || k == NAME => Some(vec![name.first_token()?.text()]),
        k if k == TEMPLATE_ID => Some(vec![name.first_child()?.first_token()?.text()]),
        k if k == TYPEDEF_NAME => {
            let inner = name.first_child();
            match inner {
                Some(n) => segments(n),
                None => Some(vec![name.first_token()?.text()]),
            }
        }
        k if k == QUALIFIED_NAME => {
            let mut out = Vec::new();
            for child in name.children() {
                out.extend(segments(child)?);
            }
            Some(out)
        }
        _ => None,
    }
}

/// Whether the file says `using namespace std;`, so that names of the standard library may
/// be written without `std::`.
pub(crate) fn uses_std(cx: &Context<'_>) -> bool {
    *cx.shared(|tree| {
        tree.root()
            .descendants()
            .filter(|n| n.kind() == USING_DIRECTIVE)
            .any(|n| n.children().any(|c| segments(c).is_some_and(|s| s == [b"std".as_slice()])))
    })
}

/// Whether a name is `std::name`, `::std::name`, or `name` alone in a file that says
/// `using namespace std;`, for one of the given names. Returns the name.
pub(crate) fn std_name<'a>(cx: &Context<'_>, name: SyntaxNode<'a>, names: &[&str]) -> Option<&'a str> {
    let segments = segments(name)?;
    let last = match segments.as_slice() {
        [std, last] if *std == b"std" => *last,
        [last] if uses_std(cx) => *last,
        _ => return None,
    };
    let last = std::str::from_utf8(last).ok()?;
    names.contains(&last).then_some(last)
}

/// The template arguments of a name, if its last segment has them.
pub(crate) fn template_args(name: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut node = name;
    loop {
        match node.kind() {
            k if k == TEMPLATE_ID => return node.child(TEMPLATE_ARGS),
            k if k == QUALIFIED_NAME || k == TYPEDEF_NAME => node = node.children().last()?,
            _ => return None,
        }
    }
}

/// The arguments of an argument list or a braced initializer, the nodes between the
/// commas. `None` if something else stands there, as a directive.
pub(crate) fn arguments(list: SyntaxNode<'_>) -> Option<Vec<SyntaxNode<'_>>> {
    let mut out = Vec::new();
    let mut expect = true;
    for element in list.elements() {
        match element {
            Element::Node(n) if expect => {
                out.push(n);
                expect = false;
            }
            Element::Token(t) if t.kind() == COMMA && !expect => expect = true,
            Element::Token(t) if [L_PAREN, R_PAREN, L_BRACE, R_BRACE].contains(&t.kind()) => {}
            _ => return None,
        }
    }
    (out.is_empty() || !expect).then_some(out)
}

/// A call of a member function, `object.name(args)` or `object->name(args)`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MemberCall<'a> {
    pub(crate) call: SyntaxNode<'a>,
    pub(crate) object: SyntaxNode<'a>,
    pub(crate) name: &'a [u8],
    pub(crate) args: SyntaxNode<'a>,
}

impl<'a> MemberCall<'a> {
    pub(crate) fn of(call: SyntaxNode<'a>) -> Option<Self> {
        let field = call.first_child().filter(|c| c.kind() == FIELD_EXPR)?;
        let args = call.child(ARG_LIST)?;
        let object = field.first_child()?;
        let member = field.children().nth(1)?;
        if member.kind() != NAME {
            return None;
        }
        Some(Self { call, object, name: member.first_token()?.text(), args })
    }

    pub(crate) fn arguments(&self) -> Option<Vec<SyntaxNode<'a>>> {
        arguments(self.args)
    }
}

/// The calls of member functions with one of the given names, found from the names' text.
pub(crate) fn member_calls<'a>(cx: &Context<'a>, names: &[&[u8]]) -> Vec<MemberCall<'a>> {
    let text = cx.text();
    if !names.iter().any(|n| contains(text, n)) {
        return Vec::new();
    }
    let index = cx.shared(MemberCalls::new);
    let tree = cx.tree();
    let mut ids: Vec<tx0_syntax::NodeId> = Vec::new();
    for name in names {
        let start = index.by_name.partition_point(|(n, _)| n.as_slice() < *name);
        ids.extend(index.by_name[start..].iter().take_while(|(n, _)| n.as_slice() == *name).map(|e| e.1));
    }
    ids.sort_unstable();
    ids.into_iter().filter_map(|id| MemberCall::of(tree.node(id))).collect()
}

/// The member calls of a file by the name of the member, built once per file and shared by
/// the rules that look for a few names.
#[derive(Debug, Default)]
struct MemberCalls {
    by_name: Vec<(Vec<u8>, tx0_syntax::NodeId)>,
}

impl MemberCalls {
    fn new(tree: &tx0_syntax::SyntaxTree) -> Self {
        let mut by_name: Vec<(Vec<u8>, tx0_syntax::NodeId)> = tree
            .root()
            .descendants()
            .filter(|n| n.kind() == tx0_cpp::kind::CALL_EXPR)
            .filter_map(|n| MemberCall::of(n).map(|c| (c.name.to_vec(), n.id())))
            .collect();
        by_name.sort();
        Self { by_name }
    }
}

/// A call whose callee is a name, possibly qualified or with template arguments, as
/// `std::move(x)` or `make_unique<T>(a)`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NamedCall<'a> {
    pub(crate) call: SyntaxNode<'a>,
    pub(crate) callee: SyntaxNode<'a>,
    pub(crate) args: SyntaxNode<'a>,
}

impl<'a> NamedCall<'a> {
    pub(crate) fn of(call: SyntaxNode<'a>) -> Option<Self> {
        let callee = call.first_child()?;
        if ![NAME_REF, QUALIFIED_NAME, TEMPLATE_ID].contains(&callee.kind()) {
            return None;
        }
        let args = call.child(ARG_LIST).or_else(|| call.child(INITIALIZER_LIST))?;
        Some(Self { call, callee, args })
    }

    pub(crate) fn arguments(&self) -> Option<Vec<SyntaxNode<'a>>> {
        arguments(self.args)
    }
}

/// The calls of the standard library's functions with one of the given names, written
/// `std::name(...)` or, in a file that says `using namespace std;`, `name(...)`. Function
/// casts with a brace list, as `std::lock_guard<std::mutex>{m}`, count as calls.
pub(crate) fn std_calls<'a>(cx: &Context<'a>, names: &[&str]) -> Vec<(NamedCall<'a>, &'a str)> {
    let text = cx.text();
    if !names.iter().any(|n| text.contains(n)) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for kind in [tx0_cpp::kind::CALL_EXPR, tx0_cpp::kind::FUNCTIONAL_CAST] {
        for node in cx.nodes_of(kind) {
            let Some(call) = NamedCall::of(node) else { continue };
            // The last identifier of the callee, checked before the name is taken apart.
            if !last_identifier(call.callee).is_some_and(|t| names.iter().any(|n| n.as_bytes() == t)) {
                continue;
            }
            if let Some(name) = std_name(cx, call.callee, names) {
                out.push((call, name));
            }
        }
    }
    out.sort_by_key(|(c, _)| c.call.text_range().start);
    out
}

/// The identifier of the last segment of a name, without template arguments: `move` for
/// `std::move`, `make_unique` for `std::make_unique<T>`.
fn last_identifier(name: SyntaxNode<'_>) -> Option<&[u8]> {
    let mut node = name;
    loop {
        match node.kind() {
            k if k == QUALIFIED_NAME => node = node.children().last()?,
            k if k == TEMPLATE_ID => node = node.first_child()?,
            _ => return node.first_token().map(tx0_syntax::SyntaxToken::text),
        }
    }
}

/// Whether `needle` occurs in `haystack`.
pub(crate) fn contains(haystack: &str, needle: &[u8]) -> bool {
    // The substring search of `str` compares many positions at once; a needle that is not
    // text cannot occur in it.
    !needle.is_empty() && std::str::from_utf8(needle).is_ok_and(|n| haystack.contains(n))
}

/// The function definition or lambda whose body holds a node.
pub(crate) fn enclosing_function(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    node.ancestors().find(|a| a.kind() == FUNCTION_DEF || a.kind() == LAMBDA_EXPR)
}

/// The function declarator of a function definition or member declaration.
pub(crate) fn function_declarator(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut stack: Vec<SyntaxNode<'_>> = node.children().collect();
    while let Some(current) = stack.pop() {
        if current.kind() == FUNCTION_DECLARATOR {
            return Some(current);
        }
        if [INIT_DECLARATOR, tx0_cpp::kind::POINTER_DECLARATOR, tx0_cpp::kind::REFERENCE_DECLARATOR]
            .contains(&current.kind())
        {
            stack.extend(current.children());
        }
    }
    None
}

/// The parameters of a function declarator.
pub(crate) fn params(declarator: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    declarator
        .child(PARAM_LIST)
        .map(|l| l.children().filter(|c| c.kind() == PARAM).collect())
        .unwrap_or_default()
}

/// The name of a function declarator as a node: a `NAME`, `QUALIFIED_NAME`,
/// `DESTRUCTOR_NAME`, `OPERATOR_NAME` or `TEMPLATE_ID`.
pub(crate) fn declarator_name(declarator: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    declarator.children().find(|c| {
        [NAME, QUALIFIED_NAME, DESTRUCTOR_NAME, OPERATOR_NAME, tx0_cpp::kind::CONVERSION_NAME, TEMPLATE_ID]
            .contains(&c.kind())
    })
}

/// The last identifier of a declared name: `f` for `A::f`, `A` for `A::~A`, with whether
/// it names a destructor.
pub(crate) fn last_name(name: SyntaxNode<'_>) -> Option<(&[u8], bool)> {
    match name.kind() {
        k if k == NAME || k == NAME_REF => Some((name.first_token()?.text(), false)),
        k if k == DESTRUCTOR_NAME => Some((name.last_token()?.text(), true)),
        k if k == TEMPLATE_ID => last_name(name.first_child()?),
        k if k == QUALIFIED_NAME => last_name(name.children().last()?),
        _ => None,
    }
}

/// Whether specifiers hold a keyword.
pub(crate) fn has_keyword(specifiers: Option<SyntaxNode<'_>>, kind: tx0_syntax::SyntaxKind) -> bool {
    specifiers.is_some_and(|s| s.child_tokens().any(|t| t.kind() == kind))
}

/// The body of a function definition.
pub(crate) fn body(def: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    def.child(COMPOUND_STMT)
        .or_else(|| def.child(tx0_cpp::kind::TRY_STMT).and_then(|t| t.child(COMPOUND_STMT)))
}

/// The source text of a node, without surrounding whitespace, on one line.
pub(crate) fn text(cx: &Context<'_>, node: SyntaxNode<'_>) -> String {
    cx.text_of(node).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether the file is a header, by its extension.
pub(crate) fn is_header(cx: &Context<'_>) -> bool {
    let path = cx.path();
    [".h", ".hh", ".hpp", ".hxx", ".h++"].iter().any(|e| path.ends_with(e))
}

/// The access of a member of a class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Access {
    Public,
    Protected,
    Private,
}

/// A member of a class body: a declaration or definition, with what the rules ask of it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Member<'a> {
    /// The `DECLARATION` or `FUNCTION_DEF`, inside a `TEMPLATE_DECL` for a member template.
    pub(crate) node: SyntaxNode<'a>,
    pub(crate) access: Access,
    /// The function declarator, for member functions.
    pub(crate) function: Option<SyntaxNode<'a>>,
    pub(crate) specifiers: Option<SyntaxNode<'a>>,
}

impl<'a> Member<'a> {
    /// The name of a member function: a `NAME`, `DESTRUCTOR_NAME`, `OPERATOR_NAME` or
    /// `CONVERSION_NAME`.
    pub(crate) fn name(&self) -> Option<SyntaxNode<'a>> {
        self.function?.children().find(|c| {
            [NAME, DESTRUCTOR_NAME, OPERATOR_NAME, tx0_cpp::kind::CONVERSION_NAME, TEMPLATE_ID]
                .contains(&c.kind())
        })
    }

    pub(crate) fn has(&self, kind: tx0_syntax::SyntaxKind) -> bool {
        has_keyword(self.specifiers, kind)
    }

    /// Whether the member says `virtual`, `override` or `final`.
    pub(crate) fn is_virtual(&self) -> bool {
        self.has(tx0_cpp::kind::VIRTUAL_KW)
            || self.function.is_some_and(|f| f.children().any(|c| c.kind() == tx0_cpp::kind::VIRT_SPECIFIER))
    }

    /// Whether a member function is defined `= default` or `= delete`, and which.
    pub(crate) fn defaulted(&self) -> Option<tx0_syntax::SyntaxKind> {
        let body = self.node.child(tx0_cpp::kind::DEFAULT_BODY)?;
        body.child_tokens()
            .map(tx0_syntax::SyntaxToken::kind)
            .find(|k| *k == tx0_cpp::kind::DEFAULT_KW || *k == tx0_cpp::kind::DELETE_KW)
    }

    /// Whether this declares data: a variable that is not static, not a type and not a
    /// function.
    pub(crate) fn is_data(&self) -> bool {
        self.function.is_none()
            && self.node.kind() == tx0_cpp::kind::DECLARATION
            && self.node.children().any(|c| c.kind() == INIT_DECLARATOR)
            && ![
                tx0_cpp::kind::STATIC_KW,
                tx0_cpp::kind::TYPEDEF_KW,
                tx0_cpp::kind::FRIEND_KW,
                tx0_cpp::kind::CONSTEXPR_KW,
            ]
            .iter()
            .any(|k| self.has(*k))
    }
}

/// The name of a class, struct or union: its last identifier.
pub(crate) fn class_name(class: SyntaxNode<'_>) -> Option<&[u8]> {
    let name = class.children().find(|c| [NAME, QUALIFIED_NAME, TEMPLATE_ID].contains(&c.kind()))?;
    last_name(name).map(|(n, _)| n)
}

/// The members of a class body in order, with their access.
pub(crate) fn class_members(class: SyntaxNode<'_>) -> Vec<Member<'_>> {
    let Some(list) = class.child(tx0_cpp::kind::MEMBER_LIST) else { return Vec::new() };
    let mut access = if class.first_token().is_some_and(|t| t.kind() == tx0_cpp::kind::CLASS_KW) {
        Access::Private
    } else {
        Access::Public
    };
    let mut out = Vec::new();
    for child in list.children() {
        match child.kind() {
            k if k == tx0_cpp::kind::ACCESS_SPEC => {
                access = match child.first_token().map(tx0_syntax::SyntaxToken::kind) {
                    Some(k) if k == tx0_cpp::kind::PUBLIC_KW => Access::Public,
                    Some(k) if k == tx0_cpp::kind::PROTECTED_KW => Access::Protected,
                    _ => Access::Private,
                };
            }
            k if k == tx0_cpp::kind::DECLARATION
                || k == FUNCTION_DEF
                || k == tx0_cpp::kind::TEMPLATE_DECL =>
            {
                let node = if k == tx0_cpp::kind::TEMPLATE_DECL {
                    match child
                        .children()
                        .find(|c| c.kind() == tx0_cpp::kind::DECLARATION || c.kind() == FUNCTION_DEF)
                    {
                        Some(inner) => inner,
                        None => continue,
                    }
                } else {
                    child
                };
                let function = function_declarator(node).filter(|f| declarator_name(*f).is_some());
                out.push(Member {
                    node,
                    access,
                    function,
                    specifiers: node.child(tx0_cpp::kind::SPECIFIERS),
                });
            }
            _ => {}
        }
    }
    out
}

/// Whether a class body holds a macro use, which may declare members the file does not
/// show, as `DISALLOW_COPY_AND_ASSIGN(T)` does.
pub(crate) fn has_macro_members(class: SyntaxNode<'_>) -> bool {
    class.child(tx0_cpp::kind::MEMBER_LIST).is_some_and(|l| {
        l.children().any(|c| {
            [tx0_cpp::kind::MACRO_INVOCATION, tx0_cpp::kind::MACRO_STMT, tx0_syntax::SyntaxKind::ERROR]
                .contains(&c.kind())
                || (c.kind() == tx0_cpp::kind::DECLARATION
                    && c.child(tx0_cpp::kind::SPECIFIERS).is_none()
                    && function_declarator(c).is_some_and(|f| {
                        declarator_name(f).is_some_and(|n| {
                            n.kind() == NAME
                                && n.text()
                                    .iter()
                                    .all(|b| b.is_ascii_uppercase() || *b == b'_' || b.is_ascii_digit())
                        })
                    }))
        }) || is_directive_inside(l)
    })
}

fn is_directive_inside(list: SyntaxNode<'_>) -> bool {
    list.children().any(|c| {
        [
            tx0_cpp::kind::IF_DIRECTIVE,
            tx0_cpp::kind::IFDEF_DIRECTIVE,
            tx0_cpp::kind::IFNDEF_DIRECTIVE,
            tx0_cpp::kind::ELSE_DIRECTIVE,
            tx0_cpp::kind::ELIF_DIRECTIVE,
        ]
        .contains(&c.kind())
    })
}

/// Whether a class has `final` after its name.
pub(crate) fn is_final(class: SyntaxNode<'_>) -> bool {
    class.child_tokens().any(|t| t.kind() == tx0_cpp::kind::IDENT && t.text() == b"final")
        || class.child(tx0_cpp::kind::VIRT_SPECIFIER).is_some_and(|v| v.text() == b"final")
}

/// The parameters of a function declarator that have no default value.
pub(crate) fn required_params(declarator: SyntaxNode<'_>) -> usize {
    params(declarator).iter().filter(|p| p.child_token(tx0_cpp::kind::EQ).is_none()).count()
}

/// Whether a parameter's type is the class itself by reference, as in a copy or move
/// constructor: `const A &`, `A &&`.
pub(crate) fn takes_own_class(param: SyntaxNode<'_>, class: &[u8]) -> bool {
    let named = param
        .child(tx0_cpp::kind::SPECIFIERS)
        .and_then(|s| s.child(TYPEDEF_NAME))
        .and_then(segments)
        .is_some_and(|s| s.last() == Some(&class));
    named && param.children().any(|c| c.kind() == tx0_cpp::kind::REFERENCE_DECLARATOR)
        || param
            .child(tx0_cpp::kind::SPECIFIERS)
            .is_some_and(|s| s.child(TYPEDEF_NAME).is_some_and(|t| t.text() == class))
            && param.children().any(|c| c.kind() == tx0_cpp::kind::REFERENCE_DECLARATOR)
}

/// Whether a block holds no statements and no comments.
pub(crate) fn empty_block(block: SyntaxNode<'_>) -> bool {
    block.children().next().is_none()
        && block
            .tokens()
            .all(|t| t.leading_trivia().all(|p| p.class() == tx0_syntax::TriviaClass::Whitespace))
}

/// Whether a qualified function name belongs to the class `name`, as `A::f` and `A::A` do
/// for `A`.
pub(crate) fn owner_is(declared: SyntaxNode<'_>, name: &[u8]) -> bool {
    let segments: Vec<_> = declared.children().collect();
    segments.len() >= 2 && segments[segments.len() - 2].first_token().is_some_and(|t| t.text() == name)
}

/// The standard library type that the specifiers of a declaration name, one of `names`,
/// with or without template arguments: `string` for `std::string s`, `vector` for
/// `const std::vector<int> &v`.
pub(crate) fn std_type<'a>(
    cx: &Context<'_>,
    specifiers: Option<SyntaxNode<'a>>,
    names: &[&str],
) -> Option<&'a str> {
    let type_name = specifiers?.child(TYPEDEF_NAME)?;
    std_name(cx, type_name.first_child().unwrap_or(type_name), names)
}

/// Whether a variable is declared as an object, not a pointer, reference or array.
pub(crate) fn by_value(decl: &crate::scope::Decl<'_>) -> bool {
    decl.declarator.is_some_and(|d| d.kind() == NAME)
}

/// The standard containers and strings, whose copies cost an allocation.
pub(crate) const HEAVY: [&str; 14] = [
    "string",
    "wstring",
    "vector",
    "map",
    "set",
    "multimap",
    "multiset",
    "unordered_map",
    "unordered_set",
    "list",
    "deque",
    "function",
    "u16string",
    "u32string",
];

/// Whether an expression makes a temporary `std::string`: a call of `std::string(...)`,
/// `std::to_string` or `std::format`, of `.str()` or `.substr(...)`, or a concatenation
/// with `+` that has such an operand or a variable declared as a `std::string`.
pub(crate) fn temporary_string(
    cx: &Context<'_>,
    scopes: &crate::scope::Scopes<'_>,
    expr: SyntaxNode<'_>,
) -> bool {
    let expr = crate::syntax::unparen(expr);
    match expr.kind() {
        k if k == tx0_cpp::kind::CALL_EXPR || k == tx0_cpp::kind::FUNCTIONAL_CAST => {
            if let Some(call) = NamedCall::of(expr) {
                return std_name(cx, call.callee, &["string", "to_string", "format"]).is_some();
            }
            MemberCall::of(expr).is_some_and(|m| {
                m.name == b"str"
                    && m.arguments().is_some_and(|a| a.is_empty())
                    && string_stream(cx, scopes, m.object)
                    || m.name == b"substr" && string_variable(cx, scopes, m.object)
            })
        }
        k if k == tx0_cpp::kind::BINARY_EXPR => crate::syntax::operation(expr).is_some_and(|o| {
            o.op() == tx0_cpp::kind::PLUS
                && (temporary_string(cx, scopes, o.left)
                    || temporary_string(cx, scopes, o.right)
                    || string_variable(cx, scopes, o.left)
                    || string_variable(cx, scopes, o.right))
        }),
        _ => false,
    }
}

/// Whether an expression names a variable declared as a string stream of the standard
/// library, whose `str()` returns a new `std::string`. Other types may return a view, as
/// simdjson's `string_builder::str()` does, so they do not count.
fn string_stream(cx: &Context<'_>, scopes: &crate::scope::Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    const STREAMS: [&str; 8] = [
        "ostringstream",
        "stringstream",
        "istringstream",
        "wostringstream",
        "wstringstream",
        "basic_ostringstream",
        "basic_stringstream",
        "basic_istringstream",
    ];
    scopes.decl_of(expr).is_some_and(|d| std_type(cx, d.specifiers, &STREAMS).is_some())
}

/// Whether an expression names a variable declared as a `std::string` object or reference.
pub(crate) fn string_variable(
    cx: &Context<'_>,
    scopes: &crate::scope::Scopes<'_>,
    expr: SyntaxNode<'_>,
) -> bool {
    scopes.decl_of(expr).is_some_and(|d| {
        std_type(cx, d.specifiers, &["string", "wstring"]).is_some()
            && d.declarator
                .is_some_and(|x| x.kind() == NAME || x.kind() == tx0_cpp::kind::REFERENCE_DECLARATOR)
    })
}

/// Whether the file ends in `.h`, a header that C may read as well.
pub(crate) fn shared_with_c(cx: &Context<'_>) -> bool {
    std::path::Path::new(cx.path()).extension().is_some_and(|e| e.eq_ignore_ascii_case("h"))
}

/// Whether a `new` expression makes an array, as `new int[n]` does.
pub(crate) fn is_array_new(new: SyntaxNode<'_>) -> bool {
    new.child(tx0_cpp::kind::TYPE_NAME).is_some_and(|t| t.child_token(tx0_cpp::kind::L_BRACK).is_some())
}

/// Whether a `delete` expression is `delete[]`.
pub(crate) fn is_array_delete(delete: SyntaxNode<'_>) -> bool {
    delete.child_token(tx0_cpp::kind::L_BRACK).is_some()
}

/// Whether an exception thrown at a node leaves the function body `body`: no `try` block
/// and no lambda between them catches or keeps it.
pub(crate) fn escapes(node: SyntaxNode<'_>, body: SyntaxNode<'_>) -> bool {
    let mut child = node;
    for ancestor in node.ancestors() {
        if ancestor == body {
            return true;
        }
        match ancestor.kind() {
            k if k == LAMBDA_EXPR || k == FUNCTION_DEF || k == CLASS_SPEC => return false,
            k if k == tx0_cpp::kind::TRY_STMT && child.kind() == COMPOUND_STMT => return false,
            _ => {}
        }
        child = ancestor;
    }
    false
}

/// The first `throw` in a function body whose exception leaves it, if any.
pub(crate) fn escaping_throw(body: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    body.descendants().filter(|n| n.kind() == tx0_cpp::kind::THROW_EXPR).find(|t| escapes(*t, body))
}

/// Whether a function declarator says `noexcept` or `noexcept(true)`.
pub(crate) fn is_noexcept(declarator: SyntaxNode<'_>) -> bool {
    declarator.child(tx0_cpp::kind::NOEXCEPT_SPEC).is_some_and(|spec| {
        let inner: Vec<_> = spec.children().collect();
        inner.is_empty()
            || (inner.len() == 1
                && inner[0].kind() == tx0_cpp::kind::LITERAL
                && inner[0].first_token().is_some_and(|t| t.kind() == tx0_cpp::kind::TRUE_KW))
    })
}

/// Whether a function declarator says `noexcept(false)`.
pub(crate) fn is_noexcept_false(declarator: SyntaxNode<'_>) -> bool {
    declarator.child(tx0_cpp::kind::NOEXCEPT_SPEC).is_some_and(|spec| {
        spec.descendants().any(|n| n.first_token().is_some_and(|t| t.kind() == tx0_cpp::kind::FALSE_KW))
    })
}

/// The specifiers of a declaration name a class template of the standard library, one of
/// `names`, as `std::unique_ptr<T>`: returns the name and the template arguments.
pub(crate) fn std_template<'a>(
    cx: &Context<'_>,
    specifiers: SyntaxNode<'a>,
    names: &[&str],
) -> Option<(&'a str, SyntaxNode<'a>)> {
    let type_name = specifiers.child(TYPEDEF_NAME)?;
    let name = type_name.first_child()?;
    let found = std_name(cx, name, names)?;
    Some((found, template_args(name)?))
}

/// Whether a declaration of a variable has `const` among its specifiers and declares no
/// pointer: the object itself is constant.
pub(crate) fn const_object(decl: &crate::scope::Decl<'_>) -> bool {
    let pointer = decl.declarator.is_some_and(|d| {
        std::iter::once(d).chain(d.descendants()).any(|n| n.kind() == tx0_cpp::kind::POINTER_DECLARATOR)
    });
    !pointer && has_keyword(decl.specifiers, tx0_cpp::kind::CONST_KW)
}

/// Whether a declaration of a variable declares a reference.
pub(crate) fn is_reference(decl: &crate::scope::Decl<'_>) -> bool {
    decl.declarator.is_some_and(|d| d.kind() == tx0_cpp::kind::REFERENCE_DECLARATOR)
}

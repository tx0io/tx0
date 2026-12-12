//! The flow record of one body: where its origins end up.
//!
//! The analysis is flow-insensitive over the SSA values of the body, which makes it cheap
//! and keeps every value's facts in one place. Each value carries a set of tokens: the
//! origins that may reach it, with the kinds each is clean for. Fields, elements and
//! pointers are folded into the value they belong to, so storing into `x.f` taints `x`.
//! Calls are looked up in the models by the names [`Lang`] gives them; a call no model
//! describes is kept in the record for the second phase, which may find its target among
//! the functions of the project, and its results are origins of their own until then.
//!
//! Checks are recognized before the flow: a value passed to a guard, compared with a
//! constant string that is not empty, or switched over string constants, is clean for the
//! guard's kinds everywhere it is used, as are the values it was computed from, up to three
//! steps back. That loses findings where the check is on another path than the sink; it
//! never adds one.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use tx0_ir::{
    Block, BlockId, Body, Call, Callee, Constant, Def, Inst, OpKind, ParamKind, Place, Pooled, Span,
    Terminator, ValueId,
};

use crate::model::{Action, Condition, Kinds, Models, Pos, Row};
use crate::record::{
    CHECK_NONE, CHECK_RESULT, CHECK_THROWS, CallRec, FlowFn, NEED, Origin, PART, SinkRec, Tok, UNKNOWN,
};

/// What the analysis needs from a language pack about one body.
pub trait Lang {
    /// The type of entry parameter `index`, as models name types, and whether the parameter
    /// carries input.
    fn param(&self, index: usize) -> (Option<String>, bool);
    /// The declared type of a local variable.
    fn local_type(&self, name: &str) -> Option<String> {
        let _ = name;
        None
    }
    /// The declared type of a field of the receiver.
    fn field_type(&self, name: &str) -> Option<String> {
        let _ = name;
        None
    }
    /// Whether a field of the receiver with this type carries input, as the request that a
    /// context type of the project holds: `c.r` of `type reqCtx struct{ r *http.Request }`
    /// in a method that reads it as a server does. The default knows no such field.
    fn input_field(&self, _ty: &str) -> bool {
        false
    }
    /// The declared type of a field of another value whose type is known.
    fn member_type(&self, owner: &str, name: &str) -> Option<String> {
        let _ = (owner, name);
        None
    }
    /// The type that a conversion, type assertion or allocation names as written.
    fn type_named(&self, written: &str) -> Option<String> {
        let _ = written;
        None
    }
    /// The name of a static callee as models name functions.
    fn static_key(&self, symbol: &str) -> String {
        symbol.to_owned()
    }
    /// The declared result type of a function of the file that a call names by the symbol
    /// the lowering gave it, as models name types, where no model gives one.
    fn returns(&self, symbol: &str) -> Option<String> {
        let _ = symbol;
        None
    }
    /// How the second phase can find the target of a call no model describes, or `None`
    /// if it cannot.
    fn target(&self, target: Target<'_>, arity: usize) -> Option<String>;
    /// Whether targets carry the types of the arguments, after a `!` and separated by
    /// commas, an unknown type empty, so that the language can tell overloads with the same
    /// number of parameters apart. The default does not.
    fn typed_targets(&self) -> bool {
        false
    }
    /// Whether a string that starts with this constant is a sink itself, as Spring's
    /// `"redirect:" + url` returned from a controller is, with the kinds and a name for
    /// messages.
    fn concat_sink(&self, prefix: &[u8]) -> Option<(Kinds, &'static str)> {
        let _ = prefix;
        None
    }
    /// Whether a value of this type is known not to be text, so that it cannot be the text
    /// of an SQL query: a request object of its own given to a method named `Execute`. Only
    /// a language whose types name declared types says so; the default knows no type.
    fn not_text(&self, ty: &str) -> bool {
        let _ = ty;
        false
    }
    /// Whether a call with this key formats its arguments into its first, a constant with
    /// verbs such as `%s`, as Go's `fmt.Sprintf`: what follows a constant scheme and host,
    /// a path segment or a query in the format, or a value that carries no input at its
    /// start, then chooses neither the host nor where a redirect goes, as for `+`.
    fn formats(&self, key: &str) -> bool {
        let _ = key;
        false
    }
}

/// A callee, for [`Lang::target`].
#[derive(Clone, Copy, Debug)]
pub enum Target<'a> {
    /// A function by the symbol the lowering gave it.
    Static(&'a str),
    /// A method by name, on a receiver of a known type or not.
    Virtual { ty: Option<&'a str>, selector: &'a str },
}

/// The positions of what a record names, which the caller turns into anchors.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spans {
    pub origins: Vec<Span>,
    pub sinks: Vec<Span>,
    pub calls: Vec<Span>,
}

/// Tokens per value are capped; beyond, new origins are dropped, which can only lose
/// findings.
const MAX_TOKS: usize = 32;
/// Rounds of the flow over all blocks before it gives up.
const MAX_ROUNDS: usize = 40;

type Toks = Vec<Tok>;

/// Adds a token, joining with a token of the same origin: clean only for kinds both are
/// clean for, with only the breadcrumbs both have. Whether the set changed.
fn add(set: &mut Toks, tok: Tok) -> bool {
    match set.binary_search_by_key(&tok.origin, |t| t.origin) {
        Ok(i) => {
            let old = set[i];
            let new =
                Tok { origin: tok.origin, removed: old.removed & tok.removed, feats: old.feats & tok.feats };
            set[i] = new;
            new != old
        }
        Err(i) if set.len() < MAX_TOKS => {
            set.insert(i, tok);
            true
        }
        Err(_) => false,
    }
}

fn add_all(set: &mut Toks, toks: &[Tok]) -> bool {
    let mut changed = false;
    for &t in toks {
        changed |= add(set, t);
    }
    changed
}

fn marked(toks: &[Tok], removed: u16, feats: u8) -> Toks {
    toks.iter()
        .map(|t| Tok { origin: t.origin, removed: t.removed | removed, feats: t.feats | feats })
        .collect()
}

/// A call split into receiver and arguments, with the names models know it by.
struct Parts<'b> {
    keys: Vec<String>,
    receiver: Option<ValueId>,
    args: &'b [ValueId],
    /// For [`Lang::target`]: the symbol or the type and selector.
    static_symbol: Option<&'b str>,
    selector: Option<&'b str>,
    ty: Option<Rc<str>>,
}

impl Parts<'_> {
    fn values(&self, pos: Pos) -> Vec<ValueId> {
        match pos {
            Pos::Receiver => self.receiver.into_iter().collect(),
            Pos::Return => Vec::new(),
            _ => self.args.iter().enumerate().filter(|(i, _)| pos.covers_arg(*i)).map(|(_, &v)| v).collect(),
        }
    }

    fn inputs(&self) -> impl Iterator<Item = ValueId> + '_ {
        self.receiver.into_iter().chain(self.args.iter().copied())
    }
}

/// Where a receiver starts: a value of the body, or a global read anew at each use.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Root {
    Value(ValueId),
    Global(tx0_ir::Sym),
}

/// See [`Analysis::call_key`].
#[derive(Clone, PartialEq, Eq, Hash)]
struct CallKey {
    name: String,
    receiver: Option<(Root, Vec<tx0_ir::Sym>)>,
    constants: Vec<String>,
}

/// The key of a conversion with the rows that match it.
type ConvertRows<'a> = Rc<(String, Vec<&'a Row>)>;

/// A call with its parts and the rows that match it, worked out once per call.
struct Resolved<'a> {
    parts: Parts<'a>,
    rows: Vec<&'a Row>,
}

struct Analysis<'a, L: Lang> {
    /// By the address of the call in the body, which is stable while the body is analyzed.
    resolved: HashMap<usize, Rc<Resolved<'a>>>,
    clean_loads: HashMap<ValueId, u16>,
    /// Kinds of sinks the body does not have, see [`Action::Disarm`].
    disarmed: u16,
    converts: HashMap<ValueId, Option<ConvertRows<'a>>>,
    body: &'a Body,
    models: &'a Models,
    lang: &'a L,
    tags: Vec<Option<Rc<str>>>,
    taint: Vec<Toks>,
    globals: HashMap<tx0_ir::Sym, Toks>,
    guarded: Vec<u16>,
    /// Per entry parameter, the kinds a guard of it, or of a value computed from it, checks
    /// it for; what callers learn from a check the function makes, see [`FlowFn::checks`].
    param_checks: Vec<u16>,
    /// The origins that stand for an entry parameter as a whole, see [`CallRec::checkable`].
    param_origins: HashSet<u16>,
    /// The values a call result was computed from, through models that pass data on.
    derived: HashMap<ValueId, Vec<ValueId>>,
    origins: Vec<Origin>,
    origin_spans: Vec<Span>,
    input_at: HashMap<u32, u16>,
    sinks: Vec<(u32, u16, String, Vec<ValueId>, Span)>,
    /// The sites and kinds in `sinks`, to add each once without looking through them all.
    sink_keys: std::collections::HashSet<(u32, u16)>,
    calls: Vec<PendingCall>,
    call_at: HashMap<u32, u16>,
    returns: Vec<Toks>,
    receiver_param: Option<ValueId>,
    /// Loads of globals that are input, see [`Models::is_input_global`], and of fields of the
    /// receiver that are, see [`Lang::input_field`].
    input_loads: Vec<ValueId>,
}

struct PendingCall {
    target: String,
    receiver: Option<ValueId>,
    args: Vec<ValueId>,
    span: Span,
    /// Unresolved, the call passes its receiver on as a getter does.
    getter: bool,
    /// The first result.
    dst: Option<ValueId>,
}

/// Analyzes one body. `key` names the function for the second phase.
#[must_use]
pub fn analyze<L: Lang>(body: &Body, key: String, models: &Models, lang: &L) -> (FlowFn, Spans) {
    let n = body.values.len();
    let receiver_param = body
        .params
        .iter()
        .position(|p| p.kind == ParamKind::Receiver)
        .and_then(|i| body.params_of(BlockId::ENTRY).get(i).copied());
    let mut a = Analysis {
        resolved: HashMap::new(),
        clean_loads: HashMap::new(),
        disarmed: 0,
        converts: HashMap::new(),
        body,
        models,
        lang,
        tags: vec![None; n],
        taint: vec![Vec::new(); n],
        globals: HashMap::new(),
        guarded: vec![0; n],
        param_checks: vec![0; body.params.len()],
        param_origins: HashSet::new(),
        derived: HashMap::new(),
        origins: Vec::new(),
        origin_spans: Vec::new(),
        input_at: HashMap::new(),
        sinks: Vec::new(),
        sink_keys: std::collections::HashSet::new(),
        calls: Vec::new(),
        call_at: HashMap::new(),
        returns: Vec::new(),
        receiver_param,
        input_loads: Vec::new(),
    };
    a.infer_tags();
    a.find_input_loads();
    a.find_guards();
    a.own_origin();
    a.closed_values();
    a.flow();
    a.finish(key)
}

impl<'a, L: Lang> Analysis<'a, L> {
    fn sites(&self) -> Vec<(BlockId, &'a Block)> {
        let body = self.body;
        body.block_ids().map(|id| (id, body.block(id))).collect()
    }

    fn tag(&self, v: ValueId) -> Option<&Rc<str>> {
        self.tags.get(v.index()).and_then(Option::as_ref)
    }

    fn parts(&self, call: &'a Call<Pooled>) -> Parts<'a> {
        let body: &'a Body = self.body;
        match call.callee {
            Callee::Static(sym) => {
                let symbol = body.symbol(sym);
                let key = self.lang.static_key(symbol);
                let all = body.list(call.args);
                let (receiver, args) = if key.ends_with(".<init>") && !all.is_empty() {
                    (Some(all[0]), &all[1..])
                } else {
                    (None, all)
                };
                Parts {
                    keys: vec![key],
                    receiver,
                    args,
                    static_symbol: Some(symbol),
                    selector: None,
                    ty: None,
                }
            }
            Callee::Virtual { receiver, selector } => {
                let sel = body.symbol(selector);
                let ty = self.tag(receiver).cloned();
                let mut keys = Vec::with_capacity(2);
                if let Some(t) = &ty {
                    keys.push(format!("{t}.{sel}"));
                }
                keys.push(format!("?.{sel}"));
                Parts {
                    keys,
                    receiver: Some(receiver),
                    args: body.list(call.args),
                    static_symbol: None,
                    selector: Some(sel),
                    ty,
                }
            }
            Callee::Value(_) | Callee::Unknown(_) => Parts {
                keys: Vec::new(),
                receiver: None,
                args: body.list(call.args),
                static_symbol: None,
                selector: None,
                ty: None,
            },
        }
    }

    fn rows(&self, parts: &Parts<'_>) -> Vec<&'a Row> {
        let models: &'a Models = self.models;
        let mut rows = Vec::new();
        for key in &parts.keys {
            models.matching(key, parts.args.len(), &mut rows);
            rows.retain(|r| r.conditions.iter().all(|c| self.holds(c, parts.args, parts.ty.as_deref())));
            if !rows.is_empty() {
                break;
            }
        }
        rows
    }

    /// Whether a condition of a row holds for a call; `ty` is the type of the receiver, if
    /// known.
    fn holds(&self, condition: &Condition, args: &[ValueId], ty: Option<&str>) -> bool {
        let typed = ty.is_some();
        let constant = |i: u16| match args.get(usize::from(i)).and_then(|&a| self.body.constant(a)) {
            Some(Constant::Str(s)) => Some(String::from_utf8_lossy(s).into_owned()),
            _ => None,
        };
        match condition {
            Condition::Type(i, ty) => {
                args.get(usize::from(*i)).and_then(|&a| self.tag(a)).is_some_and(|t| **t == **ty)
            }
            Condition::Const(i, list) => constant(*i).is_some_and(|s| list.contains(&s)),
            Condition::ConstWithout(i, text) => {
                constant(*i).is_some_and(|s| !s.to_ascii_lowercase().contains(text.as_str()))
            }
            Condition::Verbs(i, verbs) => constant(*i).is_none_or(|s| {
                verbs.iter().any(|v| s.contains(&format!("%{v}")) || s.contains(&format!("%+{v}")))
            }),
            Condition::Text(i) => {
                let Some(&a) = args.get(usize::from(*i)) else { return false };
                match self.body.def_inst(a) {
                    Some(Inst::Alloc { .. }) => false,
                    Some(Inst::Intrinsic { name, .. }) if self.body.symbol(*name) == "js.await" => false,
                    _ => !self.awaited(a),
                }
            }
            // A method of a class of the project is analysed as it is written.
            Condition::SqlText(i) => {
                !ty.is_some_and(|t| t.starts_with(':'))
                    && args.get(usize::from(*i)).is_some_and(|&a| self.sql_text(a))
            }
            Condition::Sql(i) => {
                let Some(&a) = args.get(usize::from(*i)) else { return false };
                match self.body.def_inst(a) {
                    // An object or array literal, as the options of an ORM's `query`, is not
                    // the text of a query.
                    Some(Inst::Alloc { ty: None, .. }) => false,
                    Some(Inst::Op { op: OpKind::Add | OpKind::Rem, .. }) => self.built_as_sql(a, 0),
                    Some(Inst::Call(_)) if self.formatted(a).is_some() => self.built_as_sql(a, 0),
                    _ => match self.body.constant(a) {
                        Some(Constant::Str(s)) => reads_as_sql(s),
                        _ => !typed && !self.tag(a).is_some_and(|t| self.lang.not_text(t)),
                    },
                }
            }
        }
    }

    /// Whether `v` is the text of an SQL query, see [`Condition::SqlText`].
    fn sql_text(&self, v: ValueId) -> bool {
        let sql = |name: &str| name.to_ascii_lowercase().contains("sql");
        match self.body.def_inst(v) {
            Some(Inst::Op { op: OpKind::Add | OpKind::Rem, .. }) => self.built_as_sql(v, 0),
            Some(Inst::Call(_)) if self.formatted(v).is_some() => self.built_as_sql(v, 0),
            // `cursor.execute(build_sql(...))`; not `build_query(...)`, which is often a
            // statement object, nor a method such as `session.query(User)`.
            Some(Inst::Call(Call { callee: Callee::Static(sym), .. })) => {
                let name = self.body.symbol(*sym);
                sql(name.rsplit(['.', ':', '|', '/']).next().unwrap_or(name))
            }
            _ => match self.body.constant(v) {
                Some(Constant::Str(s)) => reads_as_sql(s),
                Some(_) => false,
                None => {
                    self.tag(v).is_some_and(|t| matches!(&**t, "str" | "builtins.str"))
                        || entry_param(self.body, v)
                            .and_then(|i| self.body.params.get(i as usize))
                            .is_some_and(|p| {
                                let name = self.body.symbol(p.name);
                                sql(name) || name == "query"
                            })
                }
            },
        }
    }

    /// The template of `v` when it is `template.format(...)`: Python's `str.format`.
    fn formatted(&self, v: ValueId) -> Option<ValueId> {
        match self.body.def_inst(v) {
            Some(Inst::Call(Call { callee: Callee::Virtual { receiver, selector }, .. }))
                if self.body.symbol(*selector) == "format" =>
            {
                Some(*receiver)
            }
            _ => None,
        }
    }

    /// Whether the body notes that `v` is the result of an `await` (`js.awaited`).
    fn awaited(&self, v: ValueId) -> bool {
        let body = self.body;
        self.sites().into_iter().any(|(id, _)| {
            body.insts_of(id).iter().any(|inst| {
                matches!(inst, Inst::Intrinsic { dst: None, name, args }
                    if body.symbol(*name) == "js.awaited" && body.list(*args).first() == Some(&v))
            })
        })
    }

    /// Whether a string built with `+` has a constant piece, at any depth, that reads as
    /// SQL.
    fn built_as_sql(&self, v: ValueId, depth: u32) -> bool {
        match self.body.def_inst(v) {
            Some(Inst::Op { op: OpKind::Add, args, .. }) if depth < 8 => {
                self.body.list(*args).iter().any(|&p| self.built_as_sql(p, depth + 1))
            }
            // `template % values`: the template is the text.
            Some(Inst::Op { op: OpKind::Rem, args, .. }) if depth < 8 => {
                self.body.list(*args).first().is_some_and(|&p| self.built_as_sql(p, depth + 1))
            }
            Some(Inst::Call(_)) if depth < 8 => {
                self.formatted(v).is_some_and(|t| self.built_as_sql(t, depth + 1))
            }
            _ => matches!(self.body.constant(v), Some(Constant::Str(s)) if reads_as_sql(s)),
        }
    }

    fn calls(&self) -> Vec<(&'a Call<Pooled>, Span)> {
        let mut out = Vec::new();
        let body = self.body;
        for (id, block) in self.sites() {
            for (inst, span) in body.insts_of(id).iter().zip(body.spans_of(id)) {
                if let Inst::Call(call) = inst {
                    out.push((call, *span));
                }
            }
            if let Terminator::Call { call, .. } = &block.term {
                out.push((call, block.term_span));
            }
        }
        out
    }

    fn find_input_loads(&mut self) {
        let globals = self.models.has_input_globals();
        if !globals && self.receiver_param.is_none() {
            return;
        }
        let body = self.body;
        for (id, _) in self.sites() {
            for inst in body.insts_of(id) {
                let Inst::Load { dst, place } = inst else { continue };
                let input = match body.place(*place) {
                    Place::Global(sym) => {
                        globals && self.models.is_input_global(&self.lang.static_key(self.body.symbol(*sym)))
                    }
                    Place::Field { base, .. } => {
                        Some(*base) == self.receiver_param
                            && self.tag(*dst).is_some_and(|t| self.lang.input_field(t))
                    }
                    _ => false,
                };
                if input {
                    self.input_loads.push(*dst);
                }
            }
        }
    }

    // Types.

    fn set_tag(&mut self, v: ValueId, tag: Option<String>) -> bool {
        match (&self.tags[v.index()], tag) {
            (None, Some(t)) => {
                self.tags[v.index()] = Some(t.into());
                true
            }
            _ => false,
        }
    }

    /// Values of a number or boolean type, or a list of them, carry no text of the sender's
    /// choosing: `feed.ID` formatted with `%d`, a `List<Integer>` written to a log.
    fn closed_values(&mut self) {
        for (i, tag) in self.tags.iter().enumerate() {
            if tag.as_deref().is_some_and(closed_type) {
                self.guarded[i] |= Kinds::ALL.0;
            }
        }
    }

    fn infer_tags(&mut self) {
        let body = self.body;
        for (i, &v) in body.params_of(BlockId::ENTRY).iter().enumerate().take(body.params.len()) {
            let (tag, _) = self.lang.param(i);
            self.set_tag(v, tag);
        }
        for (i, info) in self.body.values.iter().enumerate() {
            if let Some(name) = info.name {
                let tag = self.lang.local_type(self.body.symbol(name));
                self.set_tag(ValueId(u32::try_from(i).unwrap_or(u32::MAX)), tag);
            }
        }
        for _ in 0..3 {
            let mut changed = false;
            for (id, block) in self.sites() {
                for inst in body.insts_of(id) {
                    changed |= self.tag_inst(inst);
                }
                if let Terminator::Call { call, .. } = &block.term {
                    let dst = body.list(call.dsts).first().copied();
                    changed |= self.tag_call(call, dst);
                }
                for (edge, kind) in block.term.edges() {
                    for (param, arg) in body.bindings(edge, kind) {
                        if let Some(tag) = self.tag(arg).cloned() {
                            changed |= self.set_tag(param, Some(tag.to_string()));
                        }
                    }
                }
            }
            if !changed {
                break;
            }
        }
    }

    fn tag_inst(&mut self, inst: &'a Inst<Pooled>) -> bool {
        match inst {
            Inst::Load { dst, place } if matches!(self.body.place(*place), Place::Field { .. }) => {
                let Place::Field { base, field } = self.body.place(*place) else { return false };
                let name = self.body.symbol(*field);
                let tag = match self.tag(*base) {
                    Some(t) => self
                        .models
                        .returns(&format!("{t}.{name}"), 0)
                        .map(str::to_owned)
                        .or_else(|| self.lang.member_type(t, name)),
                    None => None,
                };
                let tag = tag.or_else(|| {
                    (Some(*base) == self.receiver_param).then(|| self.lang.field_type(name)).flatten()
                });
                self.set_tag(*dst, tag)
            }
            Inst::Load { dst, place } if matches!(self.body.place(*place), Place::Global(_)) => {
                let Place::Global(sym) = self.body.place(*place) else { return false };
                let tag = self.lang.field_type(self.body.symbol(*sym));
                self.set_tag(*dst, tag)
            }
            Inst::Alloc { dst, ty: Some(ty), .. }
            | Inst::Op { dst, op: OpKind::Convert(ty) | OpKind::TypeAssert(ty), .. } => {
                let tag = self.lang.type_named(self.body.symbol(*ty));
                self.set_tag(*dst, tag)
            }
            Inst::Call(call) => self.tag_call(call, self.body.list(call.dsts).first().copied()),
            // `with Client() as c`: the object entered is, for the types the models know,
            // the one the context manager's `__enter__` gives back.
            Inst::Intrinsic { dst: Some(dst), name, args } if self.body.symbol(*name) == "py.enter" => {
                let tag = self.body.list(*args).first().and_then(|a| self.tag(*a)).map(ToString::to_string);
                self.set_tag(*dst, tag)
            }
            _ => false,
        }
    }

    fn tag_call(&mut self, call: &'a Call<Pooled>, dst: Option<ValueId>) -> bool {
        let parts = self.parts(call);
        // A constructor that keeps its arguments, `new File(dir, name)`: the object is
        // computed from them, as a result of a model that passes data on is.
        if let (Some(object), Some(key)) = (parts.receiver, parts.keys.first())
            && key.ends_with(".<init>")
            && !self.derived.contains_key(&object)
        {
            let from: Vec<ValueId> = self
                .rows(&parts)
                .iter()
                .flat_map(|r| match &r.action {
                    Action::Propagate(from, Pos::Receiver) => {
                        from.iter().flat_map(|p| parts.values(*p)).collect()
                    }
                    _ => Vec::new(),
                })
                .collect();
            if !from.is_empty() {
                self.derived.insert(object, from);
            }
        }
        let Some(dst) = dst else { return false };
        let tag = parts
            .keys
            .iter()
            .find_map(|k| self.models.returns(k, parts.args.len()).map(str::to_owned))
            .or_else(|| parts.static_symbol.and_then(|s| self.lang.returns(s)));
        let mut changed = self.set_tag(dst, tag);
        // A model that passes data on to the result: remembered for guards.
        if !self.derived.contains_key(&dst) {
            let from: Vec<ValueId> = self
                .rows(&parts)
                .iter()
                .flat_map(|r| match &r.action {
                    Action::Propagate(from, Pos::Return) => {
                        from.iter().flat_map(|p| parts.values(*p)).collect()
                    }
                    Action::Sanitize(..) => parts.inputs().collect(),
                    _ => Vec::new(),
                })
                .collect();
            if !from.is_empty() {
                self.derived.insert(dst, from);
                changed = true;
            }
        }
        changed
    }

    // Checks.

    fn guard(&mut self, v: ValueId, kinds: u16, depth: u32) {
        if let Some(i) = entry_param(self.body, v)
            && let Some(k) = self.param_checks.get_mut(i as usize)
        {
            *k |= kinds;
        }
        // A parameter is where input enters, such as the request a value was read from: a
        // check of one value read from it says nothing about the others.
        if self.guarded[v.index()] & kinds == kinds || (depth > 0 && entry_param(self.body, v).is_some()) {
            return;
        }
        self.guarded[v.index()] |= kinds;
        if depth >= 3 {
            return;
        }
        let from: Vec<ValueId> = match self.body.def_inst(v) {
            Some(Inst::Op { op, args, .. }) if !is_comparison(*op) => self.body.list(*args).to_vec(),
            _ => self.derived.get(&v).cloned().unwrap_or_default(),
        };
        for u in from {
            self.guard(u, kinds, depth + 1);
        }
    }

    /// The scheme and host of the request itself, as the browser sent them: the host
    /// header, `req.hostname`, `req.protocol`, the origin or host of `new URL(req.url)` or
    /// of `request.nextUrl`, and a clone of `request.nextUrl`. A redirect there stays on
    /// this site, so they are clean for redirects; only these values are, not what they
    /// were read from, since the path and query of the same URL are still input.
    fn own_origin(&mut self) {
        let redirect = Kinds::REDIRECT.0;
        let field_of = |body: &Body, v: ValueId| -> Option<(ValueId, String)> {
            match body.def_inst(v) {
                Some(Inst::Load { place, .. }) => match body.place(*place) {
                    Place::Field { base, field } => Some((*base, body.symbol(*field).to_owned())),
                    _ => None,
                },
                _ => None,
            }
        };
        let calls = self.calls();
        let by_dst: HashMap<ValueId, &'a Call<Pooled>> =
            calls.iter().filter_map(|(c, _)| Some((*self.body.list(c.dsts).first()?, *c))).collect();
        // `request.nextUrl`, `new URL(request.url)`: the address of the request.
        let own_url = |v: ValueId| -> bool {
            if field_of(self.body, v).is_some_and(|(_, f)| f == "nextUrl") {
                return true;
            }
            let Some(call) = by_dst.get(&v) else { return false };
            let parts = self.parts(call);
            let is_url = parts
                .static_symbol
                .is_some_and(|s| s == "URL" || s.ends_with("URL.new") || s.ends_with("URL|new"));
            is_url
                && parts.args.first().is_some_and(|&a| {
                    field_of(self.body, a).is_some_and(|(_, f)| matches!(f.as_str(), "url" | "nextUrl"))
                })
        };
        let mut own: Vec<ValueId> = Vec::new();
        for (id, _) in self.sites() {
            for inst in self.body.insts_of(id) {
                if let Inst::Load { dst, .. } = inst
                    && let Some((base, field)) = field_of(self.body, *dst)
                {
                    let mine = match field.as_str() {
                        "origin" | "host" | "hostname" | "protocol" => own_url(base),
                        _ => false,
                    } || (matches!(field.as_str(), "hostname" | "protocol")
                        && entry_param(self.body, base).is_some());
                    if mine {
                        own.push(*dst);
                    }
                }
            }
        }
        for (call, _) in &calls {
            let parts = self.parts(call);
            let Some(&dst) = self.body.list(call.dsts).first() else { continue };
            match (parts.selector, parts.receiver, parts.args) {
                // `headers.get("host")`, `req.get("x-forwarded-host")`, `c.req.header("host")`.
                (Some("get" | "header" | "getHeader"), Some(_), [name]) => {
                    if let Some(Constant::Str(n)) = self.body.constant(*name) {
                        let n = n.to_ascii_lowercase();
                        if matches!(
                            n.as_slice(),
                            b"host" | b"x-forwarded-host" | b"x-forwarded-proto" | b"origin"
                        ) {
                            own.push(dst);
                        }
                    }
                }
                // `request.nextUrl.clone()`: the same address, whose path may change.
                (Some("clone"), Some(r), []) if own_url(r) => own.push(dst),
                _ => {}
            }
        }
        for v in own {
            self.guarded[v.index()] |= redirect;
        }
    }

    fn non_empty_string(&self, v: ValueId) -> bool {
        matches!(self.body.constant(v), Some(Constant::Str(s)) if !s.is_empty())
    }

    fn find_guards(&mut self) {
        let mut found: Vec<(ValueId, u16)> = Vec::new();
        let parts_of_url = self.url_guards(&mut found);
        // The values a branch tests, as they are or negated.
        let mut tests: HashSet<ValueId> = HashSet::new();
        for (_, block) in self.sites() {
            if let Terminator::Branch { cond, .. } = &block.term {
                tests.extend(self.tests_of(*cond));
            }
        }
        let mut untested: HashSet<ValueId> = HashSet::new();
        let calls = self.calls();
        let by_dst: HashMap<ValueId, &'a Call<Pooled>> =
            calls.iter().filter_map(|(c, _)| Some((*self.body.list(c.dsts).first()?, *c))).collect();
        for &(call, _) in &calls {
            let parts = self.parts(call);
            self.held_guards(call, &parts, &by_dst, &mut found);
            let rows = self.rows(&parts);
            // `is_safe_url(x)`, `validatePath(x)`: a check of the project or a library
            // no model describes, named for what it checks.
            if rows.is_empty() {
                let name = parts.selector.or(parts.static_symbol).unwrap_or("");
                let name = name.rsplit(['.', ':', '|', '\\', '/']).next().unwrap_or(name);
                if checks_by_name(name) {
                    // Only a check whose answer is tested says the same of a repeated call:
                    // `store.FindSafely(db, r.FormValue("name"))` checks nothing for others.
                    let tested = self.body.list(call.dsts).first().is_some_and(|d| tests.contains(d));
                    if !tested {
                        untested.extend(parts.args.iter().copied());
                    }
                    found.extend(parts.args.iter().map(|&v| (v, Kinds::ALL.0)));
                }
            }
            for row in rows {
                match &row.action {
                    Action::Guard(pos, kinds) => {
                        found.extend(parts.values(*pos).into_iter().map(|v| (v, kinds.0)));
                    }
                    Action::Disarm(kinds) => self.disarmed |= kinds.0,
                    _ => {}
                }
            }
            // `"a".equals(x)` and `x.equals("a")`: an allow-list check.
            if matches!(parts.selector, Some("equals" | "equalsIgnoreCase"))
                && let (Some(r), [arg]) = (parts.receiver, parts.args)
            {
                if self.non_empty_string(r) {
                    found.push((*arg, Kinds::ALL.0));
                } else if self.non_empty_string(*arg) {
                    found.push((r, Kinds::ALL.0));
                }
            }
        }
        // `TARGETS[to]`, `ALLOWED[x]`: a value of a map or list the program holds.
        for (id, _) in self.sites() {
            for inst in self.body.insts_of(id) {
                if let Inst::Load { dst, place } = inst
                    && let Place::Index { base, key: Some(_) } | Place::Dynamic { base, .. } =
                        self.body.place(*place)
                    && self.owned_list(*base)
                    && !self.input_loads.contains(dst)
                {
                    found.push((*dst, Kinds::ALL.0));
                }
            }
        }
        self.branch_guards(&parts_of_url, &mut found);
        self.share_guards(&mut found, &untested);
        for (v, kinds) in found {
            self.guard(v, kinds, 0);
        }
    }

    /// The checks against what the program holds, into `found`: a value read from a map the
    /// program holds (`SORT_COLUMNS.getOrDefault(sort, "created_at")`), a match of a
    /// pattern it holds (`HOSTNAME.matcher(host).matches()`, `Pattern.matches(re, host)`),
    /// and data whose HMAC was compared in constant time (`hmac.compare_digest(sig,
    /// hmac.new(KEY, blob, sha256).hexdigest())`), which only a holder of the key can sign.
    #[allow(clippy::too_many_lines, reason = "one arm per form of check")]
    fn held_guards(
        &self,
        call: &'a Call<Pooled>,
        parts: &Parts<'a>,
        by_dst: &HashMap<ValueId, &'a Call<Pooled>>,
        found: &mut Vec<(ValueId, u16)>,
    ) {
        let name = parts
            .selector
            .or(parts.static_symbol)
            .map(|n| n.rsplit(['.', ':', '/', '|']).next().unwrap_or(n));
        let dst = self.body.list(call.dsts).first().copied();
        match (name, parts.receiver, parts.args) {
            // `isIP(host)`: an address holds no other text.
            (Some("isIP" | "isIPv4" | "isIPv6"), None, [v, ..]) => {
                found.push((*v, Kinds::ALL.0 & !Kinds::URL.0 & !Kinds::REDIRECT.0));
            }
            // `new URL("/", request.url)`, `new URL(`/signin?next=${next}`, url.origin)`: a
            // path on the host of the base, which a string that starts with a fixed path
            // keeps.
            (Some("URL" | "new"), _, [path, _base])
                if parts
                    .static_symbol
                    .is_some_and(|s| s == "URL" || s.ends_with("URL.new") || s.ends_with("URL|new"))
                    && self.starts_with_path(*path, 0) =>
            {
                found.extend(dst.map(|d| (d, Kinds::REDIRECT.0 | Kinds::URL.0)));
            }
            (Some("get" | "getOrDefault" | "Get" | "get_or"), Some(r), [_, ..]) if self.owned_list(r) => {
                found.extend(dst.map(|d| (d, Kinds::ALL.0)));
            }
            (Some("matches"), Some(r), []) => {
                if let Some(matcher) = by_dst.get(&r) {
                    let m = self.parts(matcher);
                    if m.selector == Some("matcher") && m.receiver.is_some_and(|p| self.owned_list(p)) {
                        found.extend(m.args.first().map(|&v| (v, Kinds::ALL.0)));
                    }
                }
            }
            (Some("matches"), None, [pattern, v]) if self.non_empty_string(*pattern) => {
                found.push((*v, Kinds::ALL.0));
            }
            // `path.matches("^[a-zA-Z0-9/_-]+$")`, `re.fullmatch(r"[a-z]+", name)`: the whole
            // value matches a pattern the program holds.
            (Some("matches"), Some(r), [pattern]) if self.non_empty_string(*pattern) => {
                found.push((r, Kinds::ALL.0));
            }
            (Some("fullmatch"), _, [pattern, v, ..]) if self.non_empty_string(*pattern) => {
                found.push((*v, Kinds::ALL.0));
            }
            (
                Some(
                    "compare_digest" | "hash_equals" | "timingSafeEqual" | "isEqual" | "Equal"
                    | "FixedTimeEquals" | "constantTimeEquals",
                ),
                _,
                args,
            ) => {
                for &arg in args {
                    // The calls the compared value was computed by, a few steps back.
                    let mut chain: Vec<&'a Call<Pooled>> = Vec::new();
                    let mut todo = vec![(arg, 0)];
                    while let Some((v, depth)) = todo.pop() {
                        let Some(c) = by_dst.get(&v) else {
                            // A copy or a conversion on the way, as `str(expected)`.
                            if let Some(Inst::Op { op, args, .. }) = self.body.def_inst(v)
                                && !is_comparison(*op)
                                && depth < 4
                            {
                                todo.extend(self.body.list(*args).iter().map(|&u| (u, depth + 1)));
                            }
                            continue;
                        };
                        chain.push(c);
                        if depth < 4 && chain.len() < 8 {
                            let p = self.parts(c);
                            todo.extend(p.receiver.iter().chain(p.args).map(|&u| (u, depth + 1)));
                        }
                    }
                    // `hmac.new(...)`, `crypto.createHmac(...)`, `HMAC(...)`, also called on
                    // the module `hmac`.
                    let is_hmac = |c: &Call<Pooled>| {
                        let p = self.parts(c);
                        let named = |n: &str| n.to_ascii_lowercase().contains("hmac");
                        p.selector.is_some_and(named)
                            || p.static_symbol.is_some_and(named)
                            || p.keys.iter().any(|k| named(k))
                            || p.ty.as_deref().is_some_and(named)
                            || p.receiver.is_some_and(|r| match self.body.def_inst(r) {
                                Some(Inst::Load { place, .. }) => match self.body.place(*place) {
                                    Place::Global(g) => named(self.body.symbol(*g)),
                                    _ => false,
                                },
                                _ => self.tag(r).is_some_and(|t| named(t)),
                            })
                    };
                    let hmac_dsts: Vec<ValueId> = chain
                        .iter()
                        .filter(|c| is_hmac(c))
                        .filter_map(|c| self.body.list(c.dsts).first().copied())
                        .collect();
                    for c in &chain {
                        let p = self.parts(c);
                        // `hmac.new(KEY, data)`, or `.update(data)` on the HMAC of Node.
                        if !is_hmac(c) && !p.receiver.is_some_and(|r| hmac_dsts.contains(&r)) {
                            continue;
                        }
                        for &a in p.args {
                            if self.body.constant(a).is_some() {
                                continue;
                            }
                            found.push((a, Kinds::ALL.0));
                            // `blob.encode()`: the data the bytes were made of.
                            let receiver = by_dst.get(&a).and_then(|d| self.parts(d).receiver);
                            found.extend(receiver.map(|r| (r, Kinds::ALL.0)));
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// Whether a string starts with a constant path on the current host, one slash and a
    /// name: `"/"`, `"/signin?next=" + next`, `` `/unsubscribe/${token}` ``.
    fn starts_with_path(&self, v: ValueId, depth: u32) -> bool {
        match self.body.constant(v) {
            Some(Constant::Str(p)) => {
                return p.starts_with(b"/") && !p.starts_with(b"//") && !p.starts_with(b"/\\");
            }
            Some(_) => return false,
            None => {}
        }
        let Some(Inst::Op { op: OpKind::Add, args, .. }) = self.body.def_inst(v) else { return false };
        let args = self.body.list(*args);
        // A template literal starts with its first piece, which may be empty.
        let first = match args {
            [empty, next, ..] if matches!(self.body.constant(*empty), Some(Constant::Str(s)) if s.is_empty()) => {
                *next
            }
            [first, ..] => *first,
            [] => return false,
        };
        depth < 4 && self.starts_with_path(first, depth + 1)
    }

    /// The checks of a URL by its parts and form, into `found`; and the values that are a
    /// part of a parsed URL, such as its host.
    fn url_guards(&mut self, found: &mut Vec<(ValueId, u16)>) -> Vec<ValueId> {
        let url_kinds = Kinds::REDIRECT.0 | Kinds::URL.0;
        // The host of a parsed URL, `urlparse(u).hostname`, `u.Hostname()`,
        // `uri.getHost()`: a check of it is a check of the URL.
        let mut parts_of_url: Vec<ValueId> = Vec::new();
        for (id, _) in self.sites() {
            for inst in self.body.insts_of(id) {
                if let Inst::Load { dst, place } = inst
                    && let Place::Field { base, field } = self.body.place(*place)
                    && url_part(self.body.symbol(*field))
                    && self.parsed(*base)
                {
                    self.derived.entry(*dst).or_insert_with(|| vec![*base]);
                    parts_of_url.push(*dst);
                }
            }
        }
        for (call, _) in self.calls() {
            let parts = self.parts(call);
            let Some(&dst) = self.body.list(call.dsts).first() else { continue };
            if let (Some(selector), Some(receiver), []) = (parts.selector, parts.receiver, parts.args) {
                if url_part(selector) && self.parsed(receiver) {
                    self.derived.entry(dst).or_insert_with(|| vec![receiver]);
                    parts_of_url.push(dst);
                }
                // `u.IsAbs()`, `uri.isAbsolute()`: a check that the URL names no host.
                if matches!(selector, "IsAbs" | "isAbsolute" | "is_absolute" | "IsAbsoluteUri") {
                    found.push((receiver, url_kinds));
                }
            }
            // `ALLOWED.has(x)`, `HOSTS.contains(x)`: membership in a set that the module or
            // the class holds, an allow-list.
            if let (
                Some("has" | "includes" | "contains" | "Contains" | "containsKey" | "ContainsKey"),
                Some(r),
                [x],
            ) = (parts.selector, parts.receiver, parts.args)
                && self.held_list(r)
            {
                found.push((*x, Kinds::ALL.0));
            }
            // `next.startsWith("//")`, `strings.HasPrefix(next, "//")`: only a check that
            // keeps a redirect on this host asks for `//`.
            let prefix = |v: ValueId| matches!(self.body.constant(v), Some(Constant::Str(s)) if s.starts_with(b"//") || s.starts_with(b"/\\"));
            let name =
                parts.selector.or(parts.static_symbol).map(|n| n.rsplit(['.', ':', '/']).next().unwrap_or(n));
            match (name, parts.receiver, parts.args) {
                (Some("startsWith" | "startswith" | "StartsWith" | "starts_with"), Some(r), [p, ..])
                    if prefix(*p) =>
                {
                    found.push((r, Kinds::REDIRECT.0));
                }
                (Some("HasPrefix" | "str_starts_with"), None, [x, p, ..]) if prefix(*p) => {
                    found.push((*x, Kinds::REDIRECT.0));
                }
                _ => {}
            }
        }
        parts_of_url
    }

    /// The checks that branches and switches make, into `found`.
    fn branch_guards(&self, parts_of_url: &[ValueId], found: &mut Vec<(ValueId, u16)>) {
        let url_kinds = Kinds::REDIRECT.0 | Kinds::URL.0;
        for (_, block) in self.sites() {
            match &block.term {
                Terminator::Branch { cond, .. } => {
                    // Each test of a condition, `a and not b`, read as one.
                    for tested in self.tests_of(*cond) {
                        // `if not parsed.netloc:`, `if (!url.host)`: whether the URL names a host.
                        if parts_of_url.contains(&tested) {
                            found.push((tested, url_kinds));
                        }
                        // `if !allowed[host] { return }`, `if _, ok := allowed[host]; !ok`:
                        // membership in a map the package holds, an allow-list.
                        let tested = match self.body.def_inst(tested) {
                            Some(Inst::Intrinsic { name, args, .. })
                                if self.body.symbol(*name) == "go.ok" =>
                            {
                                self.body.list(*args).first().copied().unwrap_or(tested)
                            }
                            _ => tested,
                        };
                        if let Some(Inst::Load { place, .. }) = self.body.def_inst(tested)
                            && let Place::Index { base, key: Some(key) } | Place::Dynamic { base, key } =
                                self.body.place(*place)
                            && self.owned_list(*base)
                        {
                            found.push((*key, Kinds::ALL.0));
                        }
                        if let Some(Inst::Op { op: OpKind::Eq | OpKind::Ne, args, .. }) =
                            self.body.def_inst(tested)
                            && let [a, b] = self.body.list(*args)
                        {
                            if self.non_empty_string(*b) {
                                found.push((*a, Kinds::ALL.0));
                            } else if self.non_empty_string(*a) {
                                found.push((*b, Kinds::ALL.0));
                            }
                            // `u.Host != ""`, `u.Host == site.Host`: a field whose comparison
                            // checks the value it was read from.
                            for &side in &[*a, *b] {
                                found.extend(self.field_guard(side));
                            }
                            // `target.netloc == site.netloc`, `urlsplit(u).hostname ==
                            // urlsplit(request.host_url).hostname`: the host of one parsed URL
                            // compared with that of another, as of the site itself.
                            if parts_of_url.contains(a)
                                && parts_of_url.contains(b)
                                && self.url_base(*a) != self.url_base(*b)
                            {
                                found.push((*a, url_kinds));
                                found.push((*b, url_kinds));
                            }
                        }
                    }
                }
                Terminator::Switch { on, arms, .. }
                    if !arms.is_empty()
                        && arms.iter().all(|(c, _)| matches!(c, Constant::Str(s) if !s.is_empty())) =>
                {
                    found.push((*on, Kinds::ALL.0));
                }
                _ => {}
            }
        }
    }

    /// The same value read or called again after its check, added to `found`; the
    /// arguments of `untested` checks are not shared with repeated calls.
    fn share_guards(&self, found: &mut Vec<(ValueId, u16)>, untested: &HashSet<ValueId>) {
        // `req.query.page` read again after its check is the same value.
        if found.iter().any(|(v, _)| self.access_path(*v).is_some()) {
            let mut same: HashMap<(ValueId, Vec<tx0_ir::Sym>), Vec<ValueId>> = HashMap::new();
            let body = self.body;
            for (id, _) in self.sites() {
                for inst in body.insts_of(id) {
                    if let Inst::Load { dst, place } = inst
                        && matches!(body.place(*place), Place::Field { .. })
                        && let Some(path) = self.access_path(*dst)
                    {
                        same.entry(path).or_default().push(*dst);
                    }
                }
            }
            let more: Vec<(ValueId, u16)> = found
                .iter()
                .filter_map(|(v, k)| Some((same.get(&self.access_path(*v)?)?, *k)))
                .flat_map(|(vs, k)| vs.iter().map(move |&w| (w, k)))
                .collect();
            found.extend(more);
        }
        // `request.args.get("next")` called again after its check gives the same value.
        if !found.is_empty() {
            let mut keyed: HashMap<CallKey, Vec<ValueId>> = HashMap::new();
            let mut key_of: HashMap<ValueId, CallKey> = HashMap::new();
            for (call, _) in self.calls() {
                let Some(&dst) = self.body.list(call.dsts).first() else { continue };
                let Some(key) = self.call_key(call) else { continue };
                keyed.entry(key.clone()).or_default().push(dst);
                key_of.insert(dst, key);
            }
            let more: Vec<(ValueId, u16)> = found
                .iter()
                .filter(|(v, _)| !untested.contains(v))
                .filter_map(|(v, k)| Some((keyed.get(key_of.get(v)?)?, *k)))
                .flat_map(|(vs, k)| vs.iter().map(move |&w| (w, k)))
                .collect();
            found.extend(more);
        }
    }

    /// The tests a branch condition makes: the condition, or the operands of its `and`,
    /// `or` and `not`, a few levels down.
    fn tests_of(&self, cond: ValueId) -> Vec<ValueId> {
        let mut out = Vec::new();
        let mut todo = vec![(cond, 0)];
        while let Some((v, depth)) = todo.pop() {
            match self.body.def_inst(v) {
                Some(Inst::Op { op: OpKind::Not | OpKind::And | OpKind::Or, args, .. }) if depth < 4 => {
                    todo.extend(self.body.list(*args).iter().map(|&a| (a, depth + 1)));
                }
                _ => out.push(v),
            }
        }
        out
    }

    /// What makes two calls give the same value: the same method or function, on the same
    /// receiver read through the same fields, with the same constant arguments. `None` for
    /// a call with an argument that is not a constant.
    fn call_key(&self, call: &'a Call<Pooled>) -> Option<CallKey> {
        let parts = self.parts(call);
        let name = parts.selector.or(parts.static_symbol)?.to_owned();
        let mut constants = Vec::with_capacity(parts.args.len());
        for &a in parts.args {
            constants.push(format!("{:?}", self.body.constant(a)?));
        }
        let receiver = parts.receiver.map(|r| {
            let (base, fields) = self.access_path(r).unwrap_or((r, Vec::new()));
            let root = match self.body.def_inst(base) {
                Some(Inst::Load { place, .. }) => match self.body.place(*place) {
                    Place::Global(g) => Root::Global(*g),
                    _ => Root::Value(base),
                },
                _ => Root::Value(base),
            };
            (root, fields)
        });
        Some(CallKey { name, receiver, constants })
    }

    /// Whether a value is a global, or a field named in capitals as constants are
    /// (`self.ALLOWED_HOSTS`): a list the program holds rather than one built from input.
    fn held_list(&self, v: ValueId) -> bool {
        match self.body.def_inst(v) {
            Some(Inst::Load { place, .. }) => match self.body.place(*place) {
                Place::Global(_) => true,
                Place::Field { field, .. } => {
                    let name = self.body.symbol(*field);
                    name.len() > 1
                        && name.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// A list or map the program holds ([`Self::held_list`]) that is not read from a
    /// parameter or from input: `ALLOWED_HOSTS`, `self.TARGETS`, but not `request.GET`.
    fn owned_list(&self, v: ValueId) -> bool {
        if !self.held_list(v) || self.input_loads.contains(&v) {
            return false;
        }
        let root = self.access_path(v).map_or(v, |(root, _)| root);
        !self.input_loads.contains(&root)
            && (Some(root) == self.receiver_param || entry_param(self.body, root).is_none())
    }

    /// Whether a value was computed in the body, as a parsed URL is, rather than read from a
    /// parameter or a field: the host of a request is no check of the values read from it.
    /// The parsed URL a part of a URL was read from.
    fn url_base(&self, part: ValueId) -> Option<ValueId> {
        self.derived.get(&part).and_then(|from| from.first().copied())
    }

    fn parsed(&self, v: ValueId) -> bool {
        entry_param(self.body, v).is_none() && !matches!(self.body.def_inst(v), Some(Inst::Load { .. }))
    }

    /// The value a field was read from and the kinds a comparison of the field checks it
    /// for, when a `guard` row with the position `receiver` names the field of its type.
    fn field_guard(&self, v: ValueId) -> Option<(ValueId, u16)> {
        let Some(Inst::Load { place, .. }) = self.body.def_inst(v) else { return None };
        let Place::Field { base, field } = self.body.place(*place) else { return None };
        let ty = self.tag(*base)?;
        let mut rows = Vec::new();
        self.models.matching(&format!("{ty}.{}", self.body.symbol(*field)), 0, &mut rows);
        let kinds = rows.iter().fold(0, |acc, r| match &r.action {
            Action::Guard(Pos::Receiver, kinds) => acc | kinds.0,
            _ => acc,
        });
        (kinds != 0).then_some((*base, kinds))
    }

    /// A value read through fields from another, as the value it starts at and the fields:
    /// `req.query.page` is `req` and `query`, `page`.
    fn access_path(&self, v: ValueId) -> Option<(ValueId, Vec<tx0_ir::Sym>)> {
        let mut fields = Vec::new();
        let mut at = v;
        while let Some(Inst::Load { place, .. }) = self.body.def_inst(at)
            && let Place::Field { base, field } = self.body.place(*place)
        {
            fields.push(*field);
            at = *base;
            if fields.len() > 4 {
                return None;
            }
        }
        if fields.is_empty() {
            return None;
        }
        fields.reverse();
        Some((at, fields))
    }

    // Flow.

    fn get(&self, v: ValueId) -> Toks {
        let g = self.guarded[v.index()];
        if g == 0 { self.taint[v.index()].clone() } else { marked(&self.taint[v.index()], g, 0) }
    }

    fn put(&mut self, v: ValueId, toks: &[Tok]) -> bool {
        add_all(&mut self.taint[v.index()], toks)
    }

    fn origin(&mut self, origin: Origin, span: Span) -> u16 {
        let i = u16::try_from(self.origins.len()).unwrap_or(u16::MAX);
        self.origins.push(origin);
        self.origin_spans.push(span);
        i
    }

    fn flow(&mut self) {
        let entry = self.body.params_of(BlockId::ENTRY).to_vec();
        for (i, &v) in entry.iter().enumerate().take(self.body.params.len()) {
            let param = self.origin(Origin::Param(u16::try_from(i).unwrap_or(u16::MAX)), Span::default());
            self.param_origins.insert(param);
            let mut toks = vec![Tok { origin: param, removed: 0, feats: 0 }];
            let (ty, input) = self.lang.param(i);
            if input {
                // A request object is input as a whole; a parameter that a framework fills
                // from one, such as a query parameter, is already a part of it.
                let whole = ty.is_some_and(|t| self.models.is_input_type(&t));
                let input = self.origin(Origin::Input, self.body.value(v).span);
                self.param_origins.insert(input);
                add(&mut toks, Tok { origin: input, removed: 0, feats: if whole { 0 } else { PART } });
            }
            self.put(v, &toks);
        }
        for _ in 0..MAX_ROUNDS {
            let mut changed = false;
            for id in self.body.block_ids() {
                changed |= self.flow_block(id);
            }
            if !changed {
                break;
            }
        }
    }

    fn flow_block(&mut self, id: BlockId) -> bool {
        let body = self.body;
        let block = body.block(id);
        let mut changed = false;
        for (inst, span) in body.insts_of(id).iter().zip(body.spans_of(id)) {
            changed |= self.flow_inst(inst, *span);
        }
        match &block.term {
            Terminator::Call { call, .. } => changed |= self.flow_call(call, block.term_span),
            Terminator::Return(values) => {
                let values = body.list(*values);
                if self.returns.len() < values.len() {
                    self.returns.resize(values.len(), Vec::new());
                }
                for (i, &v) in values.iter().enumerate() {
                    let toks = self.get(v);
                    changed |= add_all(&mut self.returns[i], &toks);
                }
            }
            _ => {}
        }
        for (edge, kind) in block.term.edges() {
            for (param, arg) in body.bindings(edge, kind) {
                let toks = self.get(arg);
                changed |= self.put(param, &toks);
            }
        }
        changed
    }

    fn place_root(place: &Place) -> Option<ValueId> {
        match *place {
            Place::Field { base, .. } | Place::Index { base, .. } | Place::Dynamic { base, .. } => Some(base),
            Place::Cell(v) | Place::Deref(v) => Some(v),
            Place::Global(_) => None,
        }
    }

    fn flow_op(&mut self, dst: ValueId, op: OpKind, args: tx0_ir::List, span: Span) -> bool {
        let (dst, op, args) = (&dst, &op, &args);
        if is_comparison(*op) {
            return false;
        }
        let args = self.body.list(*args);
        if let OpKind::Convert(ty) = op
            && let Some((key, rows)) = self.convert_rows(*dst, *ty, args.len()).as_deref()
        {
            let (key, rows) = (key.clone(), rows.clone());
            let site = 0x8000_0000 | u32::try_from(dst.index()).unwrap_or(0);
            let mut defined = false;
            for row in rows {
                match &row.action {
                    Action::Sink(pos, kinds) => {
                        let values = args
                            .iter()
                            .enumerate()
                            .filter(|(i, _)| pos.covers_arg(*i))
                            .map(|(_, &v)| v)
                            .collect();
                        self.add_sink(site, kinds.0, &key, values, span);
                    }
                    Action::Clean => defined = true,
                    _ => {}
                }
            }
            if defined {
                return false;
            }
        }
        // A string built after a constant that fixes the host or the path. An empty constant
        // that a front end puts first, as for `f"{base}?next={x}"`, is not the start.
        let start = match args {
            [empty, _, ..] if matches!(self.body.constant(*empty), Some(Constant::Str(s)) if s.is_empty()) => {
                1
            }
            _ => 0,
        };
        let fixed = match (op, args.get(start)) {
            (OpKind::Add, Some(&first)) => self.fixed_prefix(first) | self.clean_prefix(first),
            _ => 0,
        };
        if let (OpKind::Add, Some(&first)) = (op, args.first())
            && let Some(Constant::Str(prefix)) = self.body.constant(first)
            && let Some((kinds, name)) = self.lang.concat_sink(prefix)
        {
            let site = 0x4000_0000 | u32::try_from(dst.index()).unwrap_or(0);
            self.add_sink(site, kinds.0, name, args[1..].to_vec(), span);
        }
        let toks = self.combined(matches!(op, OpKind::Add), args, start, fixed);
        self.put(*dst, &toks)
    }

    fn flow_inst(&mut self, inst: &'a Inst<Pooled>, span: Span) -> bool {
        match inst {
            Inst::Const { .. }
            | Inst::Alloc { .. }
            | Inst::Havoc { .. }
            | Inst::Intrinsic { dst: None, .. } => false,
            Inst::Op { dst, op, args } => self.flow_op(*dst, *op, *args, span),
            Inst::Load { dst, place } if matches!(self.body.place(*place), Place::Field { .. }) => {
                let Place::Field { base, field } = self.body.place(*place) else { return false };
                let removed = self.field_removed(*dst, *base, *field);
                if removed == Kinds::ALL.0 {
                    return false;
                }
                let mut toks = marked(&self.get(*base), removed, PART);
                if self.input_loads.contains(dst) {
                    let site = 0x3000_0000 | u32::try_from(dst.index()).unwrap_or(0);
                    let o = self.input_origin(site, span);
                    add(&mut toks, Tok { origin: o, removed: 0, feats: 0 });
                }
                self.put(*dst, &toks)
            }
            Inst::Load { dst, place } if matches!(self.body.place(*place), Place::Global(_)) => {
                let Place::Global(g) = self.body.place(*place) else { return false };
                self.load_global(*dst, *g, span)
            }
            Inst::Load { dst, place } => {
                let place = self.body.place(*place);
                let toks = Self::place_root(place).map(|b| marked(&self.get(b), 0, PART)).unwrap_or_default();
                self.put(*dst, &toks)
            }
            Inst::Store { place, value } => {
                let place = self.body.place(*place);
                let toks = self.get(*value);
                if toks.is_empty() {
                    return false;
                }
                match place {
                    Place::Global(g) => add_all(self.globals.entry(*g).or_default(), &toks),
                    _ => match Self::place_root(place) {
                        Some(b) => self.put(b, &toks),
                        None => false,
                    },
                }
            }
            Inst::MakeClosure { dst, captures, .. } => {
                let mut toks = Vec::new();
                for &c in self.body.list(*captures) {
                    add_all(&mut toks, &self.get(c));
                }
                self.put(*dst, &toks)
            }
            Inst::Intrinsic { dst: Some(dst), name, args } => {
                if is_clean_intrinsic(self.body.symbol(*name)) {
                    return false;
                }
                let mut toks = Vec::new();
                for &a in self.body.list(*args) {
                    add_all(&mut toks, &self.get(a));
                }
                self.put(*dst, &toks)
            }
            Inst::Call(call) => self.flow_call(call, span),
        }
    }

    /// A read of a global: what was stored in it, and input of its own if it is input.
    fn load_global(&mut self, dst: ValueId, global: tx0_ir::Sym, span: Span) -> bool {
        let mut toks = self.globals.get(&global).cloned().unwrap_or_default();
        if self.input_loads.contains(&dst) {
            let site = 0x2000_0000 | u32::try_from(dst.index()).unwrap_or(0);
            let o = self.input_origin(site, span);
            add(&mut toks, Tok { origin: o, removed: 0, feats: 0 });
        }
        self.put(dst, &toks)
    }

    /// What an operation passes on from its operands, of which those after `start` are clean
    /// for `fixed`. In a string built with `+`, what follows a path segment, as in
    /// `base + "/users/" + id`, chooses neither the host nor where a redirect goes.
    fn combined(&self, concat: bool, args: &[ValueId], start: usize, fixed: u16) -> Toks {
        let mut toks = Vec::new();
        let mut later = 0;
        for (i, &a) in args.iter().enumerate() {
            let removed = if i > start { fixed | later } else { 0 };
            add_all(&mut toks, &marked(&self.get(a), removed, 0));
            if concat
                && i > start
                && let Some(Constant::Str(s)) = self.body.constant(a)
                && fixes_path(s)
            {
                later = Kinds::URL.0 | Kinds::REDIRECT.0;
            }
        }
        toks
    }

    /// What a row that passes data on from `from` passes on, with `fixed` removed from each
    /// value and, for a call that formats its arguments, what the pieces before each fix.
    fn propagated(&self, parts: &Parts<'_>, from: &[Pos], fixed: u16, key: &str) -> Toks {
        let each = if self.lang.formats(key) { self.format_fixed(parts.args) } else { None };
        let mut toks = Vec::new();
        for p in from {
            let part = if *p == Pos::Receiver { PART } else { 0 };
            if let (Some(each), false) = (&each, *p == Pos::Receiver) {
                for (i, &v) in parts.args.iter().enumerate().filter(|(i, _)| p.covers_arg(*i)) {
                    add_all(&mut toks, &marked(&self.get(v), fixed | each[i], part));
                }
                continue;
            }
            for v in parts.values(*p) {
                add_all(&mut toks, &marked(&self.get(v), fixed, part));
            }
        }
        toks
    }

    /// The kinds each argument of a call that formats them into its constant first argument
    /// is clean for, as if the string were built with `+` from the pieces of the format and
    /// the arguments in order, see [`Self::combined`]. `None` unless each verb takes the
    /// next argument, one for each.
    fn format_fixed(&self, args: &[ValueId]) -> Option<Vec<u16>> {
        let (&format, rest) = args.split_first()?;
        let Some(Constant::Str(format)) = self.body.constant(format) else { return None };
        let pieces = format_pieces(format)?;
        if pieces.len() != rest.len() + 1 {
            return None;
        }
        let mut out = vec![0; args.len()];
        let mut later = 0;
        for k in 0..rest.len() {
            let before = &pieces[k];
            if k > 0 && fixes_path(before) {
                later = Kinds::URL.0 | Kinds::REDIRECT.0;
            }
            let head = match pieces[0].as_slice() {
                [] if k > 0 => self.fixed_prefix(rest[0]) | self.clean_prefix(rest[0]),
                [] => 0,
                first => fixed_kinds(first),
            };
            out[k + 1] = head | later;
        }
        Some(out)
    }

    /// The kinds `v` makes safe at the start of a string if it is a constant, see
    /// [`fixed_kinds`].
    fn fixed_prefix(&self, v: ValueId) -> u16 {
        let Some(Constant::Str(s)) = self.body.constant(v) else { return 0 };
        fixed_kinds(s)
    }

    /// A string that starts with a value that carries no input, other than a constant,
    /// such as a base URL or path from the configuration: what comes after it chooses
    /// neither the host of a URL nor where a redirect goes.
    fn clean_prefix(&self, v: ValueId) -> u16 {
        if self.body.constant(v).is_some() || !self.taint[v.index()].is_empty() {
            return 0;
        }
        Kinds::URL.0 | Kinds::REDIRECT.0
    }

    /// The kinds the models say a field read of a value of a known type is clean for.
    fn field_removed(&mut self, dst: ValueId, base: ValueId, field: tx0_ir::Sym) -> u16 {
        if let Some(&known) = self.clean_loads.get(&dst) {
            return known;
        }
        let removed = self.tag(base).map_or(0, |t| {
            let mut rows = Vec::new();
            self.models.matching(&format!("{t}.{}", self.body.symbol(field)), 0, &mut rows);
            rows.iter().fold(0, |acc, r| match &r.action {
                Action::Clean => Kinds::ALL.0,
                Action::Sanitize(kinds, _) => acc | kinds.0,
                _ => acc,
            })
        });
        self.clean_loads.insert(dst, removed);
        removed
    }

    /// The rows for a conversion to a type, if any match, worked out once per conversion.
    fn convert_rows(&mut self, dst: ValueId, ty: tx0_ir::Sym, arity: usize) -> Option<ConvertRows<'a>> {
        if let Some(known) = self.converts.get(&dst) {
            return known.clone();
        }
        let models: &'a Models = self.models;
        let found = self.lang.type_named(self.body.symbol(ty)).and_then(|t| {
            let key = format!("{t}.<convert>");
            let mut rows = Vec::new();
            models.matching(&key, arity, &mut rows);
            (!rows.is_empty()).then(|| Rc::new((key, rows)))
        });
        self.converts.insert(dst, found.clone());
        found
    }

    fn add_sink(&mut self, site: u32, kinds: u16, key: &str, values: Vec<ValueId>, span: Span) {
        if values.is_empty() || !self.sink_keys.insert((site, kinds)) {
            return;
        }
        self.sinks.push((site, kinds, display(key), values, span));
    }

    fn input_origin(&mut self, site: u32, span: Span) -> u16 {
        if let Some(&o) = self.input_at.get(&site) {
            return o;
        }
        let o = self.origin(Origin::Input, span);
        self.input_at.insert(site, o);
        o
    }

    fn resolve(&mut self, call: &'a Call<Pooled>) -> Rc<Resolved<'a>> {
        let address = std::ptr::from_ref(call) as usize;
        if let Some(r) = self.resolved.get(&address) {
            return Rc::clone(r);
        }
        let parts = self.parts(call);
        let rows = self.rows(&parts);
        let r = Rc::new(Resolved { parts, rows });
        self.resolved.insert(address, Rc::clone(&r));
        r
    }

    fn flow_call(&mut self, call: &'a Call<Pooled>, span: Span) -> bool {
        let resolved = self.resolve(call);
        let parts = &resolved.parts;
        let rows = &resolved.rows;
        // The result: a clean row wins over a sanitizer, which wins over rows that pass data
        // on, so a wildcard row never undoes a precise one.
        let mut source: Option<Toks> = None;
        let mut sanitized: Option<Toks> = None;
        let mut passed: Option<Toks> = None;
        let mut clean = false;
        let mut changed = false;
        let key = parts.keys.first().cloned().unwrap_or_default();
        for row in rows {
            match &row.action {
                Action::Source => {
                    let o = self.input_origin(call.site, span);
                    add(source.get_or_insert_with(Vec::new), Tok { origin: o, removed: 0, feats: PART });
                }
                Action::Sink(pos, kinds) => {
                    let values = parts.values(*pos);
                    let key = if parts.ty.is_some() || parts.static_symbol.is_some() {
                        key.clone()
                    } else {
                        format!("{}.{}", row.owner, parts.selector.unwrap_or(""))
                    };
                    self.add_sink(call.site, kinds.0, &key, values, span);
                }
                Action::Sanitize(kinds, when) => {
                    let applies = when.is_empty()
                        || parts.args.iter().any(|&a| match self.body.constant(a) {
                            Some(Constant::Str(s)) => {
                                let s = String::from_utf8_lossy(s);
                                when.iter().any(|w| s.contains(w.as_str()) || s.contains(&escaped(w)))
                            }
                            _ => false,
                        });
                    let removed = if applies { kinds.0 } else { 0 };
                    let out = sanitized.get_or_insert_with(Vec::new);
                    for v in parts.inputs() {
                        add_all(out, &marked(&self.get(v), removed, 0));
                    }
                }
                Action::Propagate(from, to) => {
                    let fixed = match parts.args.first() {
                        Some(&first) if from.iter().any(|p| p.covers_arg(0)) => self.fixed_prefix(first),
                        _ => 0,
                    };
                    let toks = self.propagated(parts, from, fixed, &key);
                    match to {
                        Pos::Return => {
                            add_all(passed.get_or_insert_with(Vec::new), &toks);
                        }
                        _ => {
                            for v in parts.values(*to) {
                                changed |= self.put(v, &toks);
                            }
                        }
                    }
                }
                Action::Clean => clean = true,
                Action::Guard(..) | Action::Returns(_) | Action::Disarm(_) => {}
            }
        }
        if rows.is_empty() {
            if let Some(changed_by_call) = self.unresolved(call, parts, span) {
                return changed | changed_by_call;
            }
            // Nothing can be known of the callee: what goes in may come out.
            let mut toks = Vec::new();
            for v in parts.inputs() {
                let passed: Toks = self
                    .get(v)
                    .iter()
                    .map(|t| {
                        let need = if t.feats & PART == 0 { NEED } else { 0 };
                        Tok { feats: t.feats | UNKNOWN | need, ..*t }
                    })
                    .collect();
                add_all(&mut toks, &passed);
            }
            passed = Some(toks);
        }
        let mut result = if clean { Some(Vec::new()) } else { sanitized.or(passed) };
        if let Some(s) = source {
            add_all(result.get_or_insert_with(Vec::new), &s);
        }
        if let Some(toks) = result {
            for &dst in self.body.list(call.dsts) {
                changed |= self.put(dst, &toks);
            }
        }
        changed
    }

    /// Keeps a call that no model describes for the second phase, if the language can name
    /// its target; its results are origins of their own. `None` if it cannot.
    fn unresolved(&mut self, call: &'a Call<Pooled>, parts: &Parts<'a>, span: Span) -> Option<bool> {
        let target = match (parts.static_symbol, parts.selector) {
            (Some(symbol), _) => self.lang.target(Target::Static(symbol), parts.args.len()),
            (None, Some(selector)) => {
                self.lang.target(Target::Virtual { ty: parts.ty.as_deref(), selector }, parts.args.len())
            }
            (None, None) => None,
        }?;
        let target = if self.lang.typed_targets() {
            let types: Vec<&str> = parts.args.iter().map(|&a| self.tag(a).map_or("", |t| &**t)).collect();
            format!("{target}!{}", types.join(","))
        } else {
            target
        };
        let index = if let Some(&i) = self.call_at.get(&call.site) {
            i
        } else {
            let i = u16::try_from(self.calls.len()).unwrap_or(u16::MAX);
            let getter = parts.args.is_empty()
                && parts.selector.is_some_and(|s| {
                    s.strip_prefix("get")
                        .or_else(|| s.strip_prefix("is"))
                        .is_some_and(|rest| rest.chars().next().is_some_and(char::is_uppercase))
                });
            self.calls.push(PendingCall {
                target,
                receiver: parts.receiver,
                args: parts.args.to_vec(),
                span,
                getter,
                dst: self.body.list(call.dsts).first().copied(),
            });
            self.call_at.insert(call.site, i);
            for r in 0..self.body.list(call.dsts).len() {
                let result = u16::try_from(r).unwrap_or(u16::MAX);
                self.origin(Origin::Ret { call: i, result }, Span::default());
            }
            i
        };
        let mut changed = false;
        for (r, &dst) in self.body.list(call.dsts).iter().enumerate() {
            let result = u16::try_from(r).unwrap_or(u16::MAX);
            let o = self
                .origins
                .iter()
                .position(|o| *o == Origin::Ret { call: index, result })
                .and_then(|o| u16::try_from(o).ok());
            if let Some(o) = o {
                changed |= self.put(dst, &[Tok { origin: o, removed: 0, feats: 0 }]);
            }
        }
        Some(changed)
    }

    /// How the function answers a check it makes, see [`FlowFn::check`], and the values a
    /// branch tests or that it returns as its answer: the results of calls there are tested.
    #[allow(clippy::too_many_lines, reason = "the forms of an answer, in one place")]
    fn check_shape(&self) -> (u8, HashSet<ValueId>) {
        let mut tested: HashSet<ValueId> = HashSet::new();
        let mut returned: Vec<ValueId> = Vec::new();
        let mut throws = false;
        let unsound = self.unsound_tests();
        for (_, block) in self.sites() {
            match &block.term {
                Terminator::Branch { cond, .. } => {
                    tested.extend(self.tests_of(*cond).into_iter().filter(|v| !unsound.contains(v)));
                }
                Terminator::Return(values) => returned.extend(self.body.list(*values)),
                Terminator::Throw(_) => throws = true,
                _ => {}
            }
        }
        if !self.param_checks.iter().any(|&k| k != 0) {
            return (CHECK_NONE, tested);
        }
        if returned.is_empty() {
            return (if throws { CHECK_THROWS } else { CHECK_NONE }, tested);
        }
        // Every value returned is an answer: a constant such as `true` or `nil`, a
        // comparison, `!`, `&&` or `||` of tests, or the result of a call, as of another
        // check or of `errors.New`; and one at least is not a constant.
        let mut answers = Vec::new();
        let mut todo: Vec<(ValueId, u32)> = returned.iter().map(|&v| (v, 0)).collect();
        let mut seen: HashSet<ValueId> = HashSet::new();
        let mut computed = false;
        let mut bools = [false; 2];
        while let Some((v, depth)) = todo.pop() {
            if !seen.insert(v) {
                continue;
            }
            if let Some(c) = self.body.constant(v) {
                match c {
                    Constant::Bool(b) => bools[usize::from(*b)] = true,
                    Constant::Null | Constant::Int(0 | 1) | Constant::Zero => {}
                    _ => return (CHECK_NONE, tested),
                }
                continue;
            }
            match self.body.def_inst(v) {
                Some(Inst::Op { op, .. }) if is_comparison(*op) || matches!(op, OpKind::And | OpKind::Or) => {
                    computed = true;
                    answers.push(v);
                }
                Some(Inst::Call(call)) if self.answers_check(call) => {
                    computed = true;
                    answers.push(v);
                }
                None => match self.body.value(v).def {
                    // The value of a block, as after `a && b` or a branch: what the edges
                    // into it pass.
                    Def::Param { block, index } if block != BlockId::ENTRY && depth < 4 => {
                        for (_, b) in self.sites() {
                            for (edge, _) in b.term.edges() {
                                if edge.block == block
                                    && let Some(&a) = self.body.list(edge.args).get(index as usize)
                                {
                                    todo.push((a, depth + 1));
                                }
                            }
                        }
                    }
                    // The result of a call with a handler.
                    Def::CallResult { block, .. } if matches!(&self.body.block(block).term, Terminator::Call { call, .. } if self.answers_check(call)) =>
                    {
                        computed = true;
                        answers.push(v);
                    }
                    _ => return (CHECK_NONE, tested),
                },
                _ => return (CHECK_NONE, tested),
            }
        }
        // `if (...) return true; return false;`, or a condition the front end turned into
        // branches to `true` and `false`.
        if !computed && bools != [true, true] {
            return (CHECK_NONE, tested);
        }
        // An answer that is true where the value is unsafe, as `return u.IsAbs()` of an
        // `IsAbsoluteURL`, makes the function no check: its callers proceed on `true`.
        if answers.iter().any(|&v| self.true_when_unsafe(v, false, 0)) {
            return (CHECK_NONE, tested);
        }
        for v in answers {
            tested.extend(self.tests_of(v));
        }
        (CHECK_RESULT, tested)
    }

    /// The call of `v`: its definition, or the call with a handler whose result it is.
    fn call_of(&self, v: ValueId) -> Option<&'a Call<Pooled>> {
        match self.body.def_inst(v) {
            Some(Inst::Call(call)) => Some(call),
            Some(_) => None,
            None => match self.body.value(v).def {
                Def::CallResult { block, .. } => match &self.body.block(block).term {
                    Terminator::Call { call, .. } => Some(call),
                    _ => None,
                },
                _ => None,
            },
        }
    }

    /// Whether `v`, negated `neg` times over, is true where a value is unsafe: a test that
    /// is true for an absolute or scheme-relative address, as `u.IsAbs()`,
    /// `IsAbsoluteURL(u)` or `strings.HasPrefix(u, "//")`, not negated.
    fn true_when_unsafe(&self, v: ValueId, neg: bool, depth: u32) -> bool {
        if depth > 4 {
            return false;
        }
        match self.body.def_inst(v) {
            Some(Inst::Op { op: OpKind::Not, args, .. }) => {
                self.body.list(*args).iter().any(|&a| self.true_when_unsafe(a, !neg, depth + 1))
            }
            Some(Inst::Op { op: OpKind::And | OpKind::Or, args, .. }) => {
                self.body.list(*args).iter().any(|&a| self.true_when_unsafe(a, neg, depth + 1))
            }
            _ => !neg && self.call_of(v).is_some_and(|c| self.tests_unsafe_form(c)),
        }
    }

    /// Whether a call tests that an address is absolute or leaves its own site: a test named
    /// so (`IsAbs`, `isAbsolute`, `os.path.isabs`, `IsAbsoluteURL`, `isExternal`), or a
    /// prefix test with a bare scheme or `//`.
    fn tests_unsafe_form(&self, call: &'a Call<Pooled>) -> bool {
        let parts = self.parts(call);
        let name = parts.selector.or(parts.static_symbol).unwrap_or("");
        let name = name.rsplit(['.', ':', '|', '\\', '/']).next().unwrap_or(name);
        let lower: String = name.chars().filter(|c| *c != '_').map(|c| c.to_ascii_lowercase()).collect();
        if lower.starts_with("is")
            && (lower == "isabs" || lower.contains("absolute") || lower.contains("external"))
        {
            return true;
        }
        if !matches!(name, "HasPrefix" | "startsWith" | "startswith" | "StartsWith") {
            return false;
        }
        let Some(&prefix) = parts.args.last() else { return false };
        let Some(Constant::Str(p)) = self.body.constant(prefix) else { return false };
        let p = p.to_ascii_lowercase();
        let scheme = |s: &[u8]| !s.is_empty() && s.iter().all(u8::is_ascii_alphabetic);
        p == b"//"
            || p.starts_with(b"\\")
            || p.strip_suffix(b"://").is_some_and(scheme)
            || p.strip_suffix(b":").is_some_and(scheme)
            || matches!(p.as_slice(), b"http" | b"https")
    }

    /// The tests that do not guard where the program goes on: those of two conditions
    /// joined with `&&` or `||` where the program goes on if either holds and one holds for
    /// an unsafe value. In `if !IsRelativePath(u) && !IsAbsoluteURL(u) { return }` the
    /// program goes on where `u` is relative or absolute. The front end turns the operator
    /// into two branches that share one target; the other target of the second leaves the
    /// function, so the shared one is where the program goes on.
    fn unsound_tests(&self) -> HashSet<ValueId> {
        let mut out = HashSet::new();
        for (_, block) in self.sites() {
            let Terminator::Branch { cond: c1, then: t1, else_: e1 } = &block.term else { continue };
            for (inner, shared, c1_on_shared) in [(t1, e1, false), (e1, t1, true)] {
                let Terminator::Branch { cond: c2, then: t2, else_: e2 } = &self.body.block(inner.block).term
                else {
                    continue;
                };
                let (c2_on_shared, other) = if t2.block == shared.block {
                    (true, e2)
                } else if e2.block == shared.block {
                    (false, t2)
                } else {
                    continue;
                };
                if !matches!(self.body.block(other.block).term, Terminator::Return(_) | Terminator::Throw(_))
                {
                    continue;
                }
                if self.true_when_unsafe(*c1, !c1_on_shared, 0)
                    || self.true_when_unsafe(*c2, !c2_on_shared, 0)
                {
                    out.extend(self.tests_of(*c1));
                    out.extend(self.tests_of(*c2));
                }
            }
        }
        out
    }

    /// Whether `v` is an entry parameter, or computed from one by operations or calls that
    /// pass it on, without reading a field or an element of it.
    fn is_param_itself(&self, v: ValueId, depth: u32) -> bool {
        if entry_param(self.body, v).is_some() {
            return true;
        }
        if depth >= 3 {
            return false;
        }
        match self.body.def_inst(v) {
            Some(Inst::Op { op, args, .. }) if !is_comparison(*op) => {
                self.body.list(*args).iter().any(|&a| self.is_param_itself(a, depth + 1))
            }
            _ => self
                .derived
                .get(&v)
                .is_some_and(|from| from.iter().any(|&a| self.is_param_itself(a, depth + 1))),
        }
    }

    /// Whether a call answers a check, so that a function returning its result is a check
    /// too: one named for a check, a guard of the models, a test of a string's form, or the
    /// error a Go check returns.
    fn answers_check(&self, call: &'a Call<Pooled>) -> bool {
        let parts = self.parts(call);
        let name = parts.selector.or(parts.static_symbol).unwrap_or("");
        let name = name.rsplit(['.', ':', '|', '\\', '/']).next().unwrap_or(name);
        checks_by_name(name)
            || self.rows(&parts).iter().any(|r| matches!(r.action, Action::Guard(..)))
            || matches!(
                name,
                "startsWith"
                    | "endsWith"
                    | "startswith"
                    | "endswith"
                    | "StartsWith"
                    | "EndsWith"
                    | "HasPrefix"
                    | "HasSuffix"
                    | "includes"
                    | "has"
                    | "contains"
                    | "Contains"
                    | "containsKey"
                    | "test"
                    | "matches"
                    | "fullmatch"
                    | "IsAbs"
                    | "isAbsolute"
                    | "is_absolute"
                    | "equals"
                    | "equalsIgnoreCase"
                    | "New"
                    | "Errorf"
            )
    }

    #[allow(clippy::too_many_lines, reason = "the steps of building a record, in order")]
    fn finish(self, key: String) -> (FlowFn, Spans) {
        let toks_of = |values: &[ValueId]| -> Toks {
            let mut out = Vec::new();
            for &v in values {
                add_all(&mut out, &self.get(v));
            }
            out
        };
        let sinks: Vec<(SinkRec, Span)> = self
            .sinks
            .iter()
            .map(|(_, kinds, callee, values, span)| {
                (SinkRec { kinds: *kinds, callee: callee.clone(), toks: toks_of(values) }, *span)
            })
            .map(|(s, span)| (SinkRec { kinds: s.kinds & !self.disarmed, ..s }, span))
            .filter(|(s, _)| !s.toks.is_empty() && s.kinds != 0)
            .collect();
        let (check, tested) = self.check_shape();
        // The origins a check of `v` makes clean: a parameter only where `v` is the
        // parameter itself, or computed from it without reading a part of it.
        let checkable = |v: ValueId| -> Vec<u16> {
            let whole = self.is_param_itself(v, 0);
            self.get(v)
                .iter()
                .map(|t| t.origin)
                .filter(|o| whole || !self.param_origins.contains(o))
                .collect()
        };
        let calls: Vec<(CallRec, Span, bool)> = self
            .calls
            .iter()
            .map(|c| {
                let mut positions = vec![c.receiver.map(&checkable).unwrap_or_default()];
                positions.extend(c.args.iter().map(|&a| checkable(a)));
                (
                    CallRec {
                        checkable: positions,
                        target: c.target.clone(),
                        receiver: c.receiver.map(|r| self.get(r)).unwrap_or_default(),
                        args: c.args.iter().map(|&a| self.get(a)).collect(),
                        tested: c.dst.is_some_and(|d| tested.contains(&d)),
                    },
                    c.span,
                    c.getter,
                )
            })
            .collect();
        // Keep the calls that receive something or whose results are used.
        let mut keep = vec![false; calls.len()];
        let used_ret = |toks: &[Tok], keep: &mut Vec<bool>| -> bool {
            let mut changed = false;
            for t in toks {
                if let Origin::Ret { call, .. } = self.origins[usize::from(t.origin)]
                    && !keep[usize::from(call)]
                {
                    keep[usize::from(call)] = true;
                    changed = true;
                }
            }
            changed
        };
        for (s, _) in &sinks {
            used_ret(&s.toks, &mut keep);
        }
        for r in &self.returns {
            used_ret(r, &mut keep);
        }
        for (i, (c, _, _)) in calls.iter().enumerate() {
            // A tested call of a check function or a call of a function that may throw
            // can check what it is given; the callee says in the second phase.
            if !c.receiver.is_empty() || c.args.iter().any(|a| !a.is_empty()) {
                keep[i] = true;
            }
        }
        loop {
            tx0_budget::check();
            let mut changed = false;
            for (i, (c, _, _)) in calls.iter().enumerate() {
                if keep[i] {
                    changed |= used_ret(&c.receiver, &mut keep);
                    for a in &c.args {
                        changed |= used_ret(a, &mut keep);
                    }
                }
            }
            if !changed {
                break;
            }
        }
        let mut call_map = vec![u16::MAX; calls.len()];
        let mut kept_calls = Vec::new();
        for (i, item) in calls.into_iter().enumerate() {
            if keep[i] {
                call_map[i] = u16::try_from(kept_calls.len()).unwrap_or(u16::MAX);
                kept_calls.push(item);
            }
        }
        // Renumber the origins that are used, in their order.
        let mut used = vec![false; self.origins.len()];
        let mark = |toks: &[Tok], used: &mut Vec<bool>| {
            for t in toks {
                used[usize::from(t.origin)] = true;
            }
        };
        for (s, _) in &sinks {
            mark(&s.toks, &mut used);
        }
        for r in &self.returns {
            mark(r, &mut used);
        }
        for (c, _, _) in &kept_calls {
            mark(&c.receiver, &mut used);
            for a in &c.args {
                mark(a, &mut used);
            }
        }
        let mut origin_map = vec![u16::MAX; self.origins.len()];
        let mut origins = Vec::new();
        let mut origin_spans = Vec::new();
        for (i, o) in self.origins.iter().enumerate() {
            let o = match *o {
                Origin::Ret { call, result } if used[i] => {
                    let mapped = call_map[usize::from(call)];
                    if mapped == u16::MAX {
                        continue;
                    }
                    Origin::Ret { call: mapped, result }
                }
                o if used[i] => o,
                _ => continue,
            };
            origin_map[i] = u16::try_from(origins.len()).unwrap_or(u16::MAX);
            origins.push(o);
            origin_spans.push(self.origin_spans[i]);
        }
        let remap = |toks: &[Tok]| -> Toks {
            let mut out: Toks = toks
                .iter()
                .filter(|t| origin_map[usize::from(t.origin)] != u16::MAX)
                .map(|t| Tok { origin: origin_map[usize::from(t.origin)], ..*t })
                .collect();
            out.sort_by_key(|t| t.origin);
            out
        };
        let params = u16::try_from(self.body.params.len()).unwrap_or(u16::MAX);
        let checks = if check == CHECK_NONE {
            Vec::new()
        } else {
            self.param_checks
                .iter()
                .enumerate()
                .map(|(i, &k)| {
                    let (ty, input) = self.lang.param(i);
                    // The request a value was read from, and the receiver, are no value
                    // the check makes clean.
                    let whole = input
                        || ty.as_deref().is_some_and(|t| self.models.is_input_type(t))
                        || self.body.params.get(i).is_some_and(|p| p.kind == ParamKind::Receiver);
                    if whole { 0 } else { k }
                })
                .collect()
        };
        let check = if checks.iter().any(|&k| k != 0) { check } else { CHECK_NONE };
        let checks = if check == CHECK_NONE { Vec::new() } else { checks };
        let mut spans = Spans { origins: origin_spans, ..Spans::default() };
        let mut f = FlowFn {
            key,
            params,
            has_receiver: self.body.params.first().is_some_and(|p| p.kind == ParamKind::Receiver),
            rest: self.body.params.last().is_some_and(|p| p.kind == ParamKind::Rest),
            origins,
            returns: self.returns.iter().map(|r| remap(r)).collect(),
            check,
            checks,
            ..FlowFn::default()
        };
        for (s, span) in sinks {
            f.sinks.push(SinkRec { toks: remap(&s.toks), ..s });
            spans.sinks.push(span);
        }
        for (c, span, getter) in kept_calls {
            let mut target = c.target;
            if getter {
                target.insert(0, '~');
            }
            let checkable = c
                .checkable
                .iter()
                .map(|list| {
                    let mut out: Vec<u16> =
                        list.iter().map(|&o| origin_map[usize::from(o)]).filter(|&o| o != u16::MAX).collect();
                    out.sort_unstable();
                    out.dedup();
                    out
                })
                .collect();
            f.calls.push(CallRec {
                target,
                receiver: remap(&c.receiver),
                args: c.args.iter().map(|a| remap(a)).collect(),
                tested: c.tested,
                checkable,
            });
            spans.calls.push(span);
        }
        (f, spans)
    }
}

/// The kinds a constant string at the start of a value makes safe: a scheme and host fix
/// where a URL goes, a path that starts with one slash and a name fixes where a redirect
/// goes, and a query or fragment, `?` or `#` first, leaves the address as it is.
#[must_use]
pub fn fixed_kinds(s: &[u8]) -> u16 {
    if let Some(at) = s.windows(3).position(|w| w == b"://")
        && at > 0
        && s[..at].iter().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'.' | b'-'))
    {
        let host = &s[at + 3..];
        if let Some(end) = host.iter().position(|b| matches!(b, b'/' | b'?' | b'#'))
            && end > 0
            && !host[..end].contains(&b'%')
        {
            return Kinds::URL.0 | Kinds::REDIRECT.0;
        }
        return 0;
    }
    match s {
        [b'/', second, ..] if *second != b'/' && *second != b'\\' => Kinds::REDIRECT.0,
        // A query or a fragment of the current address: what follows stays in it.
        [b'?' | b'#', ..] => Kinds::URL.0 | Kinds::REDIRECT.0,
        _ => 0,
    }
}

/// The constant pieces of a format string around its verbs, one more than the verbs, with
/// `%%` read as `%`. `None` for a verb that takes an argument out of order, as `%[2]s`, or
/// a width or precision from an argument, as `%*d`.
fn format_pieces(format: &[u8]) -> Option<Vec<Vec<u8>>> {
    let mut pieces = vec![Vec::new()];
    let mut i = 0;
    while i < format.len() {
        let b = format[i];
        i += 1;
        if b != b'%' {
            pieces.last_mut()?.push(b);
            continue;
        }
        if format.get(i) == Some(&b'%') {
            pieces.last_mut()?.push(b'%');
            i += 1;
            continue;
        }
        while let Some(&c) = format.get(i) {
            match c {
                b'+' | b'-' | b'#' | b' ' | b'0'..=b'9' | b'.' => i += 1,
                b'[' | b'*' => return None,
                _ => break,
            }
        }
        format.get(i)?;
        i += 1;
        pieces.push(Vec::new());
    }
    Some(pieces)
}

/// Whether a piece of a string reads as SQL: it holds a keyword that starts or joins the
/// clauses of a statement.
fn reads_as_sql(s: &[u8]) -> bool {
    const WORDS: [&str; 14] = [
        "select ", "insert ", "update ", "delete ", "where ", "from ", "order by", "group by", "values",
        "join ", " and ", " or ", "limit ", " set ",
    ];
    let lower = s.to_ascii_lowercase();
    WORDS.iter().any(|w| lower.windows(w.len()).any(|x| x == w.as_bytes()))
}

/// Whether a constant in the middle of a string holds a path segment, a query or a
/// fragment: `/users/`, `?id=`, `#top`.
fn fixes_path(s: &[u8]) -> bool {
    s.windows(2).any(|w| w[0] == b'/' && (w[1].is_ascii_alphanumeric() || w[1] == b'_'))
        || s.contains(&b'?')
        || s.contains(&b'#')
}

fn is_comparison(op: OpKind) -> bool {
    matches!(
        op,
        OpKind::Eq
            | OpKind::Ne
            | OpKind::Lt
            | OpKind::Le
            | OpKind::Gt
            | OpKind::Ge
            | OpKind::Not
            | OpKind::TypeIs(_)
    )
}

fn is_clean_intrinsic(name: &str) -> bool {
    matches!(
        name,
        "go.len"
            | "go.cap"
            | "go.ok"
            | "go.recovered"
            | "go.defer"
            | "go.go"
            | "go.make"
            | "go.select"
            | "java.has_next"
            | "java.class"
            | "java.array_size"
            | "java.check_failed"
            | "java.assertion_error"
            | "java.match_error"
            | "java.monitorenter"
            | "java.monitorexit"
    )
}

/// Whether a field or a method without arguments gives the host of a URL.
fn url_part(name: &str) -> bool {
    matches!(
        name,
        "hostname"
            | "host"
            | "netloc"
            | "origin"
            | "Host"
            | "Hostname"
            | "getHost"
            | "getAuthority"
            | "authority"
    )
}

/// `\n` as written in source, for `when=` lists of constants that the lowering kept as
/// written.
fn escaped(s: &str) -> String {
    s.replace('\n', "\\n").replace('\r', "\\r")
}

/// Whether a function's name says that it checks its arguments: `is_safe_url`,
/// `validatePath`, `isAllowedHost`, `_allow_redirect`, `isSiteUrl`, `sanitize_filename`. A value passed to one counts as
/// checked, for every kind of sink.
/// Whether values of the type `ty`, as the languages name it, hold a number or a boolean,
/// or a list, set or optional of them.
fn closed_type(ty: &str) -> bool {
    const CLOSED: &[&str] = &[
        "int",
        "long",
        "short",
        "byte",
        "double",
        "float",
        "boolean",
        "bool",
        "Integer",
        "Long",
        "Short",
        "Byte",
        "Double",
        "Float",
        "Boolean",
        "BigInteger",
        "BigDecimal",
        "int8",
        "int16",
        "int32",
        "int64",
        "uint",
        "uint8",
        "uint16",
        "uint32",
        "uint64",
        "uintptr",
        "float32",
        "float64",
        "i8",
        "i16",
        "i32",
        "i64",
        "i128",
        "isize",
        "u8",
        "u16",
        "u32",
        "u64",
        "u128",
        "usize",
        "f32",
        "f64",
        "number",
        "bigint",
        "UUID",
        "Uuid",
    ];
    const LISTS: &[&str] =
        &["List", "ArrayList", "Set", "HashSet", "Collection", "Iterable", "Optional", "Vec", "Array"];
    let ty = ty.trim().trim_start_matches("[]").trim_start_matches('*').trim_end_matches("[]");
    if let (Some(open), Some(close)) = (ty.find('<'), ty.rfind('>')) {
        let outer = ty[..open].rsplit('.').next().unwrap_or("");
        return open < close
            && LISTS.contains(&outer)
            && ty[open + 1..close].split(',').all(closed_type)
            && !ty[open + 1..close].contains('<');
    }
    let last = ty.rsplit(['.', ':']).next().unwrap_or(ty);
    !last.is_empty() && CLOSED.contains(&last)
}

fn checks_by_name(name: &str) -> bool {
    const WORDS: [&str; 11] = [
        "safe",
        "valid",
        "allow",
        "whitelist",
        "permitted",
        "sanitiz",
        "sanitis",
        "trusted",
        "issite",
        "sameorigin",
        "samehost",
    ];
    if name.len() < 4 || name.len() > 64 {
        return false;
    }
    // `_allow_redirect`, `isSiteUrl`, `is_same_origin`: compared without case or `_`.
    let lower: String = name.chars().filter(|c| *c != '_').map(|c| c.to_ascii_lowercase()).collect();
    // `unsafe_*`, `invalidate`, `disallowed`: the opposite, or not a check.
    !lower.contains("unsafe")
        && !lower.contains("invalidat")
        && !lower.contains("disallow")
        && !lower.contains("shallow")
        && WORDS.iter().any(|w| lower.contains(w))
}

/// A callee as messages show it: the last segment of a package path and the method,
/// `exec.Command` for `os/exec.Command`.
#[must_use]
pub fn display(key: &str) -> String {
    let key = key.strip_prefix("?.").unwrap_or(key);
    let (owner, method) = key.rsplit_once('.').unwrap_or(("", key));
    let owner = owner.rsplit('/').next().unwrap_or(owner);
    let method = if method == "<init>" { "new" } else { method };
    if method == "default" && !owner.is_empty() {
        return owner.to_owned();
    }
    if owner.is_empty() || owner == "*" || owner == "builtins" || owner == "global" || owner == "php" {
        method.to_owned()
    } else {
        format!("{owner}.{method}")
    }
}

/// Whether a value is defined as a parameter of the entry block.
#[must_use]
pub fn entry_param(body: &Body, v: ValueId) -> Option<u32> {
    match body.value(v).def {
        Def::Param { block: BlockId::ENTRY, index } => Some(index),
        _ => None,
    }
}

#[cfg(test)]
mod format_tests {
    use super::{Kinds, fixed_kinds, format_pieces};

    #[test]
    fn pieces_of_a_format_around_its_verbs() {
        let pieces = |f: &str| {
            format_pieces(f.as_bytes())
                .map(|p| p.into_iter().map(|p| String::from_utf8(p).unwrap()).collect::<Vec<_>>())
        };
        assert_eq!(pieces("%s/summary?%s").unwrap(), ["", "/summary?", ""]);
        assert_eq!(pieces("100%% of %-5.2f").unwrap(), ["100% of ", ""]);
        assert_eq!(pieces("plain").unwrap(), ["plain"]);
        assert_eq!(pieces("%[2]s %[1]s"), None);
        assert_eq!(pieces("%*d"), None);
        assert_eq!(pieces("trailing %"), None);
    }

    #[test]
    fn a_query_or_fragment_first_stays_on_the_address() {
        assert_eq!(fixed_kinds(b"?page="), Kinds::URL.0 | Kinds::REDIRECT.0);
        assert_eq!(fixed_kinds(b"#top"), Kinds::URL.0 | Kinds::REDIRECT.0);
        assert_eq!(fixed_kinds(b"//"), 0);
    }
}

#[cfg(test)]
mod closed_type_tests {
    use super::closed_type;

    #[test]
    fn numbers_booleans_and_lists_of_them() {
        for ty in [
            "int64",
            "int",
            "*int",
            "[]int64",
            "java.lang.Integer",
            "List<Integer>",
            "java.util.List<Long>",
            "bool",
            "number",
            "u32",
            "Optional<UUID>",
        ] {
            assert!(closed_type(ty), "{ty}");
        }
        for ty in [
            "string",
            "String",
            "List<String>",
            "Map<String, Integer>",
            "List<List<Integer>>",
            "",
            "Integerish",
            "any",
        ] {
            assert!(!closed_type(ty), "{ty}");
        }
    }
}
